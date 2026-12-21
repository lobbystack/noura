/**
 * Dedicated Solution detail pages (EN, FR, and ES), one entry per solution route.
 * Grounded strictly in shipped Noura features, honest roadmap boundaries, and sync plan limits.
 */
import type { PartName } from '$lib/components/AppPart.svelte';
import type { Locale } from '$lib/i18n';

export const solutionSlugs = [
	'small-business',
	'ai-agents',
	'team-projects',
	'local-ai',
	'developers',
	'solo',
	'voice-workflows',
	'privacy',
	'students',
	'course-notes',
	'linux',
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
	'small-business': {
		slug: 'small-business',
		name: 'Small businesses & teams',
		shortSummary:
			'Open Markdown company brain, Orbs, and encrypted sync for up to 20.',
		title: 'Open Shared Brain & Workspace for Small Teams · Noura',
		description:
			'Run your company from one open Markdown workspace your team and AI agents both own. Built-in boards, tasks, calendar, Orbs, and encrypted sync for up to 20 members from $4/mo yearly.',
		category: 'Audiences',
		heading: ['One shared brain', 'your team and agents own.'],
		intro:
			'Closed cloud apps scatter client briefs, task boards, call transcripts, and agent memory behind per-seat bills and proprietary databases. Noura keeps your entire company workspace in one plain Markdown folder synced end-to-end for up to 20 members from $4 a month billed yearly, or self-hosted free under MIT.',
		setupNote: 'Typical company workspace',
		plugins: ['Projects', 'Tasks', 'Calendar', 'Chat', 'Orbs', 'Transcription'],
		syncSummary:
			'Standard ($4/mo yearly, 1 GB, 20 members) or Plus ($8/mo yearly, 10 workspaces, up to 100 GB)',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Team project tasks grouped by due date in Noura',
		},
		workflowsHeading: ['Replace closed silos', 'with one open folder.'],
		workflowsIntro:
			'Keep company docs, tasks, schedules, transcripts, and autonomous routines working from the same live Markdown files.',
		workflows: [
			{
				title: 'Meeting transcripts turned into assigned work',
				body: 'Record calls locally, save clean Markdown transcripts beside client briefs, and let Chat or an Orb turn open questions into tasks on shared project boards.',
			},
			{
				title: 'Scheduled Orbs with zero credit tax',
				body: 'Run weekday Orbs to flag overdue deliverables, prepare morning briefings, and update project docs using your team’s approved API keys or local Ollama models.',
			},
			{
				title: 'Built to grow through modular plugins',
				body: 'Start with built-in Tasks, Projects, Calendar, Voice, Chat, and Orbs. Ask Chat to build custom internal plugins offline, on a boundary designed to expand toward future team communication plugins on the same folder.',
			},
			{
				title: 'Zero-knowledge sync or MIT self-hosting',
				body: 'Each device encrypts files before upload so sync servers never read client records. One owner plan on Standard ($4/mo yearly) or Plus ($8/mo yearly) covers up to 20 members, or self-host free.',
			},
		],
		stepsHeading: ['Set up a team workspace', 'in a single afternoon.'],
		steps: [
			{
				title: 'Create company or client workspaces',
				body: 'Run one shared workspace on Standard or separate up to 10 client spaces on Plus, each with its own plugins and members.',
			},
			{
				title: 'Connect your team’s AI provider and Orbs',
				body: 'Store approved API keys in each OS keychain and define weekday Orbs in Markdown for status checks and call follow-ups.',
			},
			{
				title: 'Invite up to 20 teammates',
				body: 'Share end-to-end encrypted sync where invited members join free, or run the MIT sync server on company hardware.',
			},
		],
		guarantees: [
			{
				value: '$4',
				title: 'Monthly (billed yearly) for up to 20 members',
				body: 'Standard gives 1 workspace, 1 GB, and up to 20 members at $4/mo yearly ($5 monthly). Invited teammates join free and use the owner’s storage.',
			},
			{
				value: '100%',
				title: 'Portable Markdown company archive',
				body: 'Every brief, task, board, transcript, and agent memory file stays plain Markdown on your machines, ready to back up or move anytime.',
			},
		],
		faqs: [
			{
				question: 'Can we separate workspaces by client or department?',
				answer:
					'Yes. Plus ($8/mo billed yearly) includes 10 synced workspaces with 10 GB of storage and an optional 100 GB upgrade ($16/mo yearly). Local workspaces have no count limit.',
			},
			{
				question: 'Do invited teammates have to buy a paid seat?',
				answer:
					'No. Joining someone else’s workspace is free on all three plans and counts toward the workspace owner’s storage. One owner on Standard or Plus can invite up to 20 members.',
			},
			{
				question: 'Can we self-host sync and keep every file on our own hardware?',
				answer:
					'Yes. The sync server is open source under the MIT license and runs on your own infrastructure at $0 license cost, storing end-to-end encrypted data only.',
			},
		],
		related: ['ai-agents', 'team-projects', 'privacy'],
	},
	'ai-agents': {
		slug: 'ai-agents',
		name: 'Long-running AI agents',
		shortSummary:
			'Schedule sandboxed Orbs on your Markdown workspace with zero credit tax.',
		title: 'Long-Running AI Agents (Orbs) on Local Markdown · Noura',
		description:
			'Delegate morning briefings, task creation, folder watching, and external tool calls over Code Mode MCP to sandboxed Orbs running directly on your open Markdown workspace with zero metered credit tax.',
		category: 'Workflows',
		heading: ['Delegate recurring work', 'to sandboxed AI agents.'],
		intro:
			'Hand daily briefings, task triage, meeting follow-ups, and folder monitoring to Orbs defined as plain Markdown files. They run directly on your open workspace inside an OS sandbox, call external tools on demand via Code Mode MCP, pause behind device-signed approvals, and carry zero metered credit tax.',
		setupNote: 'Autonomous agent workflow',
		plugins: ['Orbs', 'Chat', 'Tasks', 'Projects', 'Calendar'],
		syncSummary:
			'Free locally with your own API keys or Ollama; syncs with any team plan',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'Noura workspace showing an AI agent creating tasks and updating project notes',
		},
		workflowsHeading: ['Proactive routines,', 'inspectable at every step.'],
		workflowsIntro:
			'Keep agent instructions, schedules, and persistent memory as plain Markdown files right beside the work they maintain.',
		workflows: [
			{
				title: 'Morning briefings and folder watchers',
				body: 'Schedule Orbs to review due tasks and calendar blocks at 08:00, or trigger them when a new meeting transcript lands in a folder. They create tasks, update project docs, and save persistent memory in plain Markdown.',
			},
			{
				title: 'External tools on demand via Code Mode MCP',
				body: 'Connect Orbs and Chat to your external work tools through outbound Code Mode MCP. Agents discover and call tools only when a step requires them instead of stuffing huge schemas into every prompt.',
			},
			{
				title: 'OS sandbox and device-signed approvals',
				body: 'Every shell command runs inside an OS sandbox with taint tracking. Before an Orb deletes files, writes outside its scope, or contacts a new external site, it pauses for your device-signed approval on desktop or mobile.',
			},
			{
				title: 'Your models, zero metered credit tax',
				body: 'Bring API keys for 300+ providers kept in your OS keychain, sign in with ChatGPT Plus or Pro, or run local Ollama models offline. Noura adds zero per-action markup and sells no credit packs.',
			},
		],
		stepsHeading: ['Put your first Orb', 'to work in minutes.'],
		steps: [
			{
				title: 'Define an Orb in plain Markdown',
				body: 'Write the routine’s goal, schedule or file-watch trigger, and exact allowed tools inside a Markdown file in your workspace.',
			},
			{
				title: 'Connect your model and external tools',
				body: 'Add an API key in your OS keychain or select local Ollama, then attach any outbound Code Mode MCP tools the routine needs.',
			},
			{
				title: 'Review runs and approve sensitive steps',
				body: 'Let Orbs prepare briefings and update routine lists automatically while confirming destructive or external actions from your computer or phone.',
			},
		],
		guarantees: [
			{
				value: '$0',
				title: 'AI credit markup from Noura',
				body: 'Run Chat and Orbs with your own API keys, ChatGPT Plus or Pro, or local Ollama models with zero per-action fees.',
			},
			{
				value: 'Local',
				title: 'OS sandbox and signed approvals',
				body: 'Commands execute inside an OS sandbox on your machine, secrets stay in your OS keychain, and risky steps pause for device-signed approval.',
			},
		],
		faqs: [
			{
				question: 'How are Orbs different from interactive Chat?',
				answer:
					'Chat is your interactive workspace assistant for live questions, edits, shell commands, and building new custom plugins offline. Orbs are proactive long-running agents defined in Markdown files that wake on schedules or workspace events, keep persistent Markdown memory, and wait behind device-signed approval gates.',
			},
			{
				question: 'How does Noura keep autonomous commands safe?',
				answer:
					'Each Orb can only call the tools listed in its file and executes commands inside an OS sandbox with Rule of Two taint protection. Deleting files, stepping outside scope, or reaching a new external host requires your explicit approval on desktop or mobile.',
			},
			{
				question: 'Can I run Orbs offline without paying for cloud tokens?',
				answer:
					'Yes. Point Noura at Ollama running on your computer so Orbs read your Markdown folder and complete routines locally with zero cloud traffic.',
			},
		],
		related: ['small-business', 'local-ai', 'developers'],
	},
	'team-projects': {
		slug: 'team-projects',
		name: 'Team projects & boards',
		shortSummary:
			'Connect project briefs, task boards, Orbs, and E2EE team sync.',
		title: 'Shared Team Projects & Task Boards in Markdown · Noura',
		description:
			'Keep client briefs, project boards, due dates, autonomous status Orbs, and end-to-end encrypted sync in one open Markdown folder for teams up to 20 members.',
		category: 'Workflows',
		heading: ['From kickoff brief', 'to shipped project.'],
		intro:
			'When specs sit in one app and task boards live in another, context gets copied twice and falls out of date. Keep briefs, tasks, project boards, and morning status Orbs inside the same encrypted Markdown folder.',
		setupNote: 'Team project setup',
		plugins: ['Projects', 'Tasks', 'Calendar', 'Chat', 'Orbs'],
		syncSummary:
			'Standard ($4/mo yearly) or Plus ($8/mo yearly), up to 20 members',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Team project tasks grouped by due date with task details open',
		},
		workflowsHeading: ['One open folder', 'for specs and delivery.'],
		workflowsIntro:
			'Give every teammate and every agent the same live files, boards, and deadlines without duplicating context.',
		workflows: [
			{
				title: 'Kickoff briefs linked straight to tasks',
				body: 'Turn open questions inside a project brief into dated deliverables, manually or by asking Chat to extract them into Tasks.',
			},
			{
				title: 'Due-date lists and project boards on one source',
				body: 'Switch between grouped due-date queues, calendar timelines, and project boards backed by the same plain Markdown files.',
			},
			{
				title: 'Automated morning progress briefings',
				body: 'Schedule a weekday Orb to surface overdue deliverables, summarize yesterday’s edits, and prepare standup notes without manual chasing.',
			},
			{
				title: 'Encrypted sync across 20 members',
				body: 'Collaborate end-to-end across macOS, Windows, and Linux under one owner plan where invited teammates join free.',
			},
		],
		stepsHeading: ['Launch a shared board', 'in minutes.'],
		steps: [
			{
				title: 'Turn on Projects, Tasks, and Calendar',
				body: 'Enable the built-in plugins once for the shared workspace so every member gets the same views and agent tools.',
			},
			{
				title: 'Draft the brief and link deliverables',
				body: 'Write the kickoff document in Markdown and attach tasks, due dates, and an optional weekly status Orb.',
			},
			{
				title: 'Enable encrypted sync',
				body: 'Invite up to 20 teammates on Standard or Plus, or run the MIT sync server internally.',
			},
		],
		guarantees: [
			{
				value: '20',
				title: 'Members per synced workspace',
				body: 'Included on both Standard ($4/mo yearly) and Plus ($8/mo yearly), with invited teammates joining free.',
			},
			{
				value: '10',
				title: 'Synced workspaces on Plus',
				body: 'Separate client accounts or departments with 10 GB (or 100 GB) of end-to-end encrypted storage.',
			},
		],
		faqs: [
			{
				question: 'Do team members need the same operating system?',
				answer:
					'No. Teammates can mix macOS, Windows, and Linux inside the same synced workspace.',
			},
			{
				question: 'What happens if two teammates edit a file at the same time?',
				answer:
					'Noura tracks file revisions and surfaces overlapping changes for review instead of silently discarding edits.',
			},
			{
				question: 'Can we self-host sync instead of using a hosted plan?',
				answer:
					'Yes. Deploy the MIT-licensed sync server on your own machine or cloud infrastructure at $0 license cost.',
			},
		],
		related: ['small-business', 'ai-agents', 'privacy'],
	},
	'local-ai': {
		slug: 'local-ai',
		name: 'Local AI & MCP',
		shortSummary:
			'Ollama, OS keychain keys, Chat, Orbs, and two-way MCP on local files.',
		title: 'Local AI with Ollama, Chat, Orbs & Two-Way MCP · Noura',
		description:
			'Run Ollama locally, store API keys in your OS keychain, delegate to sandboxed Orbs, build custom plugins offline in Chat, and connect external tools with two-way MCP.',
		category: 'Workflows',
		heading: ['AI on your terms.', 'Keys stay in your keychain.'],
		intro:
			'Run Ollama offline on your own hardware, bring API keys for 300+ providers, or sign in with ChatGPT Plus or Pro. Keep every secret in your OS keychain, connect external tools over outbound Code Mode MCP, and expose your open Markdown folder to trusted coding agents through Noura’s built-in MCP server.',
		setupNote: 'AI & two-way MCP setup',
		plugins: ['Chat', 'Orbs', 'Tasks', 'Projects'],
		syncSummary: 'Works completely offline with Ollama, or with any sync plan',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'AI chat in Noura reading tasks and writing updates to the workspace',
		},
		workflowsHeading: ['Clear boundaries', 'for every AI call.'],
		workflowsIntro:
			'Every model, tool, and approval rule makes data flow explicit so you always know what stays local and what leaves your device.',
		workflows: [
			{
				title: 'Completely local with Ollama',
				body: 'Point Chat and Orbs at Ollama on your machine so notes, tasks, and prompts stay on your hardware offline.',
			},
			{
				title: '300+ providers and ChatGPT Plus or Pro',
				body: 'Connect keys for OpenAI, Anthropic, Google Gemini, Mistral, DeepSeek, xAI, and hundreds more, or sign in with ChatGPT. Web search cites sources without an extra key, and Noura charges zero credit markup.',
			},
			{
				title: 'Interactive Chat plus custom plugin creation',
				body: 'Use Chat directly on your folder to edit files, run sandboxed shell commands, or describe a missing workflow and compile a new sandboxed plugin offline with zero developer setup.',
			},
			{
				title: 'Two-way MCP for open tools',
				body: 'Outbound Code Mode MCP lets Chat and Orbs call external work tools on demand without bloating prompts. The built-in inbound MCP server lets trusted external coding agents work inside your Noura folder.',
			},
		],
		stepsHeading: ['Connect AI', 'without handing over keys.'],
		steps: [
			{
				title: 'Select Ollama or add an API key',
				body: 'Provider keys live inside macOS Keychain, Windows Credential Manager, or Linux secret storage, never inside your workspace files.',
			},
			{
				title: 'Choose your approval mode',
				body: 'Switch Chat to Ask to confirm every edit while testing, or keep Auto and approve destructive, out-of-scope, or new external actions. Orbs pause for device-signed approvals.',
			},
			{
				title: 'Wire up outbound or inbound MCP',
				body: 'Add external Code Mode MCP servers for Chat and Orbs, or copy the inbound MCP config when connecting trusted coding agents to your folder.',
			},
		],
		guarantees: [
			{
				value: 'OS',
				title: 'System keychain credential storage',
				body: 'API keys never write to workspace files, local caches, diagnostic logs, or sync snapshots.',
			},
			{
				value: '300+',
				title: 'Providers, Ollama, and ChatGPT',
				body: 'Switch models or move offline anytime without changing a single Markdown note or task file.',
			},
		],
		faqs: [
			{
				question: 'Does Noura see my API keys or sell AI credits?',
				answer:
					'No. Keys stay in your OS credential store, requests go directly to your chosen provider or local Ollama, and Noura adds zero token markup.',
			},
			{
				question: 'Are chat histories and Orb memories saved in my workspace?',
				answer:
					'Yes. Both Chat logs and persistent Orb memory save as readable Markdown files right inside your folder.',
			},
			{
				question: 'Do inbound external MCP clients ask for confirmation on every edit?',
				answer:
					'No. Inbound MCP runs without per-call prompts, so connect only external coding agents and tools you trust.',
			},
		],
		related: ['ai-agents', 'developers', 'privacy'],
	},
	developers: {
		slug: 'developers',
		name: 'Developers & AI builders',
		shortSummary:
			'Git-friendly Markdown, two-way MCP, and sandboxed WebAssembly plugins.',
		title: 'Open Markdown Workspace, Two-Way MCP & Wasm Plugins · Noura',
		description:
			'Work with Git-friendly Markdown folders, two-way MCP (outbound Code Mode and built-in inbound server), sandboxed WebAssembly plugins in Rust or TypeScript, and an MIT sync server.',
		category: 'Audiences',
		heading: ['Git-friendly files.', 'Two-way MCP and Wasm inside.'],
		intro:
			'Edit specs and tasks in Neovim, VS Code, or scripts while Noura watches disk updates. Connect external coding agents through the built-in MCP server, give Chat and Orbs outbound Code Mode MCP, and build sandboxed WebAssembly plugins in Rust, TypeScript, or directly inside Chat.',
		setupNote: 'Typical developer workspace',
		plugins: ['Chat', 'Orbs', 'Tasks', 'Projects', 'Custom plugins'],
		syncSummary:
			'Git, Plus sync, or self-hosted MIT sync server on your own infrastructure',
		visual: { kind: 'part', name: 'mcp' },
		workflowsHeading: ['Open files, shared core,', 'sandboxed extensions.'],
		workflowsIntro:
			'The desktop app, WebAssembly plugins, and built-in MCP server all call the same shared Rust services on your local folder.',
		workflows: [
			{
				title: 'External editors and clean Git diffs',
				body: 'Specs, notes, tasks, and agent files stay plain Markdown on disk. Edit from any terminal or IDE while Noura reloads disk changes and flags overlapping edits.',
			},
			{
				title: 'Inbound MCP server plus outbound Code Mode MCP',
				body: 'Expose your workspace to external coding agents via the built-in MCP server (`noura mcp`), and let Chat and Orbs discover and call external MCP tools on demand without dumping schemas into context.',
			},
			{
				title: 'Sandboxed WebAssembly plugins in Rust or TypeScript',
				body: 'Build custom native views and agent tools with the Rust SDK or TypeScript kit under explicit user permissions, or ask Chat to compile and stage a new plugin offline.',
			},
			{
				title: 'MIT open-source app and sync server',
				body: 'Inspect the full desktop client, plugin host, and encrypted sync server on GitHub, build from source, or self-host sync on your own machine.',
			},
		],
		stepsHeading: ['Extend and automate', 'in minutes.'],
		steps: [
			{
				title: 'Point Noura at a repo or project folder',
				body: 'Keep architecture notes, decision logs, and task files committed right beside source code whenever you want.',
			},
			{
				title: 'Connect two-way MCP',
				body: 'Copy the inbound MCP config for your trusted coding agents, and add outbound Code Mode MCP endpoints for Chat and Orbs.',
			},
			{
				title: 'Ship a custom WebAssembly plugin',
				body: 'Author a plugin in Rust or TypeScript using the official SDKs, or describe a tool in Chat to compile and stage one offline.',
			},
		],
		guarantees: [
			{
				value: 'MIT',
				title: 'Open-source app, SDK, and sync server',
				body: 'The desktop app, workspace file parser, plugin SDKs, and encrypted sync server are all MIT licensed.',
			},
			{
				value: 'Wasm',
				title: 'Sandboxed capability boundary',
				body: 'Every built-in and third-party plugin runs inside a WebAssembly sandbox with user-approved permissions and never receives raw OS credentials.',
			},
		],
		faqs: [
			{
				question: 'Can I keep a Noura workspace inside a Git repository?',
				answer:
					'Yes. Notes, tasks, projects, Orb files, and workspace configuration are plain text files built for clean diffs and version control.',
			},
			{
				question: 'How do custom plugins handle permissions and testing?',
				answer:
					'Every plugin declares the capabilities it needs and runs inside a WebAssembly sandbox. TypeScript and Rust SDKs include local test runners backed by the same host services as the desktop app.',
			},
			{
				question: 'Can I build Noura from source?',
				answer:
					'Yes. Install the pinned Rust toolchain from the repository, build the shipped WebAssembly plugins, and run the desktop binary directly from source.',
			},
		],
		related: ['ai-agents', 'local-ai', 'linux'],
	},
	solo: {
		slug: 'solo',
		name: 'Solo & researchers',
		shortSummary:
			'Long-lived Markdown second brain with local voice and personal Orbs.',
		title: 'Open Personal Second Brain for Solo Makers & Researchers · Noura',
		description:
			'Build a long-lived research archive of PDFs, plain Markdown notes, offline voice dictation, and personal Orbs with zero vendor lock-in.',
		category: 'Audiences',
		heading: ['A personal second brain', 'readable ten years from now.'],
		intro:
			'Keep papers, long-form drafts, daily schedules, and personal routines in one plain Markdown folder you back up with Time Machine, rsync, or Git. Dictate offline and let personal Orbs handle morning briefings and triage on your own files.',
		setupNote: 'Typical solo workspace',
		plugins: ['Tasks', 'Calendar', 'Dictation', 'Chat', 'Orbs'],
		syncSummary:
			'Offline (no account) or Free / Standard encrypted sync across your computers',
		visual: { kind: 'part', name: 'calendar-day' },
		workflowsHeading: ['Quiet writing space,', 'ready for personal agents.'],
		workflowsIntro:
			'Keep team boards hidden when you work alone so your folder stays focused on reading, writing, and daily planning.',
		workflows: [
			{
				title: 'Reference PDFs right beside synthesis notes',
				body: 'Open research PDFs and images in tabs next to your Markdown drafts inside the same folder.',
			},
			{
				title: 'Hands-free offline dictation',
				body: 'Download on-device speech models to dictate thoughts into Noura or paste recognized text straight into other writing apps.',
			},
			{
				title: 'Personal Orbs for daily briefings and triage',
				body: 'Schedule a morning Orb to surface open tasks and reading notes, or keep AI completely local with Ollama on your own hardware.',
			},
			{
				title: 'Fast local search that never traps your data',
				body: 'Find quotes across hundreds of papers and notes in milliseconds. Delete the local search cache anytime and Noura rebuilds it straight from your Markdown files.',
			},
		],
		stepsHeading: ['Start with your', 'existing notes folder.'],
		steps: [
			{
				title: 'Open your archive folder',
				body: 'Point Noura at an existing directory of Markdown notes and PDFs without migrating into a proprietary vault.',
			},
			{
				title: 'Keep only the plugins you want',
				body: 'Switch on Dictation, Tasks, Calendar, Chat, or Orbs while leaving unused tools turned off.',
			},
			{
				title: 'Back up or sync on your terms',
				body: 'Keep using Time Machine, rsync, or Git locally, or turn on Free or Standard encrypted sync across your machines.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Account required locally',
				body: 'Install Noura and work offline indefinitely without creating an account.',
			},
			{
				value: '100%',
				title: 'Portable Markdown files',
				body: 'Every note, task, and agent memory file stays standard Markdown readable in any text editor.',
			},
		],
		faqs: [
			{
				question: 'Can I open an existing folder of Markdown files?',
				answer:
					'Yes. Open your existing folder directly as a Noura workspace without converting or moving your files.',
			},
			{
				question: 'Will Noura modify notes I only open to read?',
				answer:
					'No. Opening, viewing, and closing an unchanged note leaves it byte-for-byte identical on disk.',
			},
			{
				question: 'Can I run AI and dictation with zero cloud traffic?',
				answer:
					'Yes. Pair local Ollama models in AI settings with downloaded on-device speech models for dictation.',
			},
		],
		related: ['ai-agents', 'local-ai', 'voice-workflows'],
	},
	'voice-workflows': {
		slug: 'voice-workflows',
		name: 'Voice & meeting notes',
		shortSummary:
			'Dictate offline, transcribe calls locally, and trigger post-call Orbs.',
		title: 'Offline Voice Dictation & Local Meeting Transcription · Noura',
		description:
			'Dictate notes locally, capture microphone and system audio on your computer with zero meeting bots, and trigger Orbs to turn Markdown transcripts into assigned tasks.',
		category: 'Workflows',
		heading: ['Capture speech locally.', 'Turn calls into tasks.'],
		intro:
			'Skip third-party meeting bots joining your calls. Capture microphone and system audio with speech-to-text models running on your computer, dictate into any desktop app, and let an Orb convert finished Markdown transcripts into decisions and tasks.',
		setupNote: 'Voice & agent workflow setup',
		plugins: ['Dictation', 'Transcription', 'Orbs', 'Tasks'],
		syncSummary:
			'Speech models stay on device; Markdown transcripts sync optionally',
		visual: { kind: 'part', name: 'plugins' },
		workflowsHeading: ['From spoken word', 'to assigned Markdown tasks.'],
		workflowsIntro:
			'Audio capture and speech recognition run directly on your computer so raw recordings stay under your control.',
		workflows: [
			{
				title: 'Dictate into Noura or other desktop apps',
				body: 'Speak quick drafts into Markdown notes or paste recognized speech straight into email and messaging apps.',
			},
			{
				title: 'Capture microphone and system audio',
				body: 'Transcribe both sides of client calls, interviews, and lectures using local speech models without cloud bots.',
			},
			{
				title: 'Automatic post-meeting Orb follow-ups',
				body: 'Trigger an Orb as soon as transcription finishes to summarize decisions, update project notes, and log assigned tasks in Markdown.',
			},
			{
				title: 'Device-only model storage',
				body: 'Downloaded speech models and microphone choices remain in your local app data folder, separate from synced workspace files.',
			},
		],
		stepsHeading: ['Start transcribing', 'with zero cloud audio bots.'],
		steps: [
			{
				title: 'Turn on Dictation and Transcription',
				body: 'Enable both speech plugins in Settings > Plugins for the workspaces that need them.',
			},
			{
				title: 'Download a local speech model',
				body: 'Pick a model from the built-in catalog directly onto your machine.',
			},
			{
				title: 'Attach a post-meeting Orb',
				body: 'Configure an Orb to watch finished transcripts and extract action items straight into Tasks.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Meeting bots joining your calls',
				body: 'Audio captures locally through microphone and system audio without third-party call participants.',
			},
			{
				value: 'Local',
				title: 'On-device speech engine',
				body: 'Voice recognition runs offline on your own machine and saves plain Markdown transcripts.',
			},
		],
		faqs: [
			{
				question: 'Do speech models count against my sync storage?',
				answer:
					'No. Speech models and device audio preferences live in your local app data directory, separate from synced workspaces.',
			},
			{
				question: 'Can an Orb summarize transcripts completely offline?',
				answer:
					'Yes. Pair Transcription with local Ollama models so neither raw audio nor transcript text leaves your computer.',
			},
			{
				question: 'Does Dictation work outside Noura?',
				answer:
					'Yes. Noura can paste recognized speech directly into other applications on your desktop.',
			},
		],
		related: ['ai-agents', 'small-business', 'local-ai'],
	},
	privacy: {
		slug: 'privacy',
		name: 'Privacy & file ownership',
		shortSummary:
			'Plain Markdown on disk, device-signed agent grants, and E2EE sync.',
		title: 'Plain-File Ownership, Agent Sandboxing & Zero-Knowledge Sync · Noura',
		description:
			'Plain Markdown files you own on disk, zero app telemetry, cookie-free site counts, OS-sandboxed agents with device-signed approvals, and optional E2EE or MIT self-hosted sync.',
		category: 'Ownership',
		heading: ['Plain files first.', 'Encrypted sync optional.'],
		intro:
			'Every local feature runs offline without our servers. Your workspace is a folder of plain Markdown files on disk, AI agents execute inside an OS sandbox with device-signed approvals, and optional sync encrypts everything before upload.',
		setupNote: 'Core ownership guarantees',
		plugins: ['Works with any plugin combination'],
		syncSummary: 'Optional E2EE hosted sync or MIT self-hosted sync server',
		visual: { kind: 'part', name: 'file-tree' },
		workflowsHeading: ['Built for permanent', 'file ownership.'],
		workflowsIntro:
			'These boundaries apply across the desktop app, WebAssembly plugins, Chat, Orbs, MCP, and sync.',
		workflows: [
			{
				title: 'Plain Markdown files on your disk',
				body: 'Every note, task, project, transcript, and agent memory record stays a normal Markdown file you can back up, diff, or edit anywhere.',
			},
			{
				title: 'OS-sandboxed agents and keychain secrets',
				body: 'Orbs run commands inside an OS sandbox and pause for device-signed approvals before risky or external actions. API keys stay inside your OS keychain.',
			},
			{
				title: 'End-to-end encrypted sync',
				body: 'Devices encrypt every file locally before upload. Hosted servers hold encrypted data only and cannot read your workspace.',
			},
			{
				title: 'Zero app telemetry and MIT open source',
				body: 'The desktop app sends zero analytics or crash tracking, and noura.app counts visits without cookies. Audit the client and sync server on GitHub under MIT.',
			},
		],
		stepsHeading: ['Verify ownership', 'on your own machine.'],
		steps: [
			{
				title: 'Inspect your workspace folder',
				body: 'Open any note, task, project, or Orb file in TextEdit, Notepad, or Vim and see standard Markdown.',
			},
			{
				title: 'Keep external backups anytime',
				body: 'Back up your folder with Time Machine, rsync, or Git, and delete the local search cache without losing a single file.',
			},
			{
				title: 'Audit or self-host sync',
				body: 'Review the open-source client and sync server on GitHub under the MIT license, or host sync on your own hardware.',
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
				body: 'Read, audit, modify, and self-host without proprietary server lock-in.',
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
					'Every file already lives on your computer as plain Markdown, and you can self-host the MIT open-source sync server.',
			},
			{
				question: 'Where are legal terms and privacy details published?',
				answer:
					'Our Privacy policy, Terms, and Cookie policy are published in English, French, and Spanish in the site footer.',
			},
		],
		related: ['small-business', 'ai-agents', 'developers'],
	},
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
			'Campus Wi-Fi drops and student budgets stay tight. Noura runs offline on macOS, Windows, and Linux for $0, opens syllabus PDFs beside your Markdown notes, and leaves you with portable files you own years later.',
		setupNote: 'Typical student workspace',
		plugins: ['Tasks', 'Calendar', 'Transcription', 'Chat (optional)'],
		syncSummary: 'Free app + Free sync (1 workspace, 100 MB, up to 4 members)',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura showing course notes beside organized semester folders',
		},
		workflowsHeading: ['Built for lectures,', 'labs, and group projects.'],
		workflowsIntro:
			'Turn on Tasks, Calendar, and Transcription inside your semester workspace while keeping personal folders uncluttered.',
		workflows: [
			{
				title: 'Lecture notes beside syllabus PDFs',
				body: 'Open slides and assigned readings in tabs next to your Markdown notes, then search across every class offline.',
			},
			{
				title: 'One calendar for exams and labs',
				body: 'Enter syllabus due dates as tasks and view every deadline alongside class blocks on the month or week calendar.',
			},
			{
				title: 'Group projects up to 4 classmates',
				body: 'Share an encrypted workspace on the Free sync plan (100 MB, 4 members) to split tasks and draft reports together.',
			},
			{
				title: 'On-device transcription and optional local AI',
				body: 'Run local speech models on your laptop to transcribe study sessions, and optionally connect local Ollama to review notes without cloud uploads.',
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
				body: 'The desktop app is free forever under MIT. Free sync covers 1 workspace, 100 MB, unlimited devices, and up to 4 members.',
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
					'Yes. Notes, tasks, calendars, local search, speech models, and Ollama all run offline on your laptop.',
			},
			{
				question: 'What if our group project needs more than 100 MB?',
				answer:
					'Standard sync ($4/mo yearly) expands one workspace to 1 GB and up to 20 members, and invited classmates join free.',
			},
		],
		related: ['course-notes', 'voice-workflows', 'solo'],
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
			'Stop scattering class notes across slides, browser PDFs, and phone reminders. Open your syllabus beside your Markdown lecture notes and map every assignment onto one offline calendar.',
		setupNote: 'Course workflow setup',
		plugins: ['Tasks', 'Calendar', 'Transcription', 'Chat (optional)'],
		syncSummary: 'Offline or Free sync across your laptop and lab computer',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Calendar view displaying exam dates and assignment deadlines',
		},
		workflowsHeading: ['From syllabus PDF', 'to finished semester.'],
		workflowsIntro:
			'Everything for a single term stays searchable offline in one plain Markdown folder and portable afterward.',
		workflows: [
			{
				title: 'Syllabus PDFs in the next tab',
				body: 'Keep reading lists and slide decks open right beside the Markdown note where you summarize them.',
			},
			{
				title: 'Syllabus dates turned into tasks',
				body: 'Enter midterm dates, lab hand-ins, and paper drafts as dated tasks linked back to course notes, or ask Chat to extract them.',
			},
			{
				title: 'Fast search across all courses',
				body: 'Look up a theorem or term in the command palette to find both the lecture note and the handout offline.',
			},
			{
				title: 'Local voice review',
				body: 'Transcribe recorded study groups locally into plain Markdown for exam review.',
			},
		],
		stepsHeading: ['Organize a term', 'in three steps.'],
		steps: [
			{
				title: 'Create a folder per course',
				body: 'Drop PDFs and weekly Markdown notes into course subfolders inside your semester workspace.',
			},
			{
				title: 'Log every deadline once',
				body: 'Add assignments in Tasks with due dates so they automatically appear on the Calendar.',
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
				body: 'Read PDFs, search notes, and check upcoming deadlines even without Wi-Fi.',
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
					'Yes. Your semester is a normal folder of Markdown files and PDFs you can keep on any drive or Git repo.',
			},
			{
				question: 'Can AI help turn a syllabus note into tasks?',
				answer:
					'Yes. Ask Chat to extract deadlines from a course note into Tasks. Turn on Ask mode whenever you want to confirm each creation.',
			},
			{
				question: 'Does local search read inside Markdown notes?',
				answer:
					'Yes. Local search covers filenames, note contents, tasks, and projects completely offline.',
			},
		],
		related: ['students', 'voice-workflows', 'solo'],
	},
	linux: {
		slug: 'linux',
		name: 'Linux users',
		shortSummary:
			'MIT open-source Markdown notes, tasks, calendar, and Orbs in native Rust.',
		title: 'Open-Source Notes, Tasks, Calendar & Agents for Linux · Noura',
		description:
			'Run a native Rust workspace on Linux for plain Markdown notes, free Tasks, Calendar, Chat, and Orbs with MIT open-source cross-device sync across Linux, macOS, and Windows.',
		category: 'Audiences',
		heading: ['Built on Linux first.', 'MIT open source and local files.'],
		intro:
			'Linux has great text editors, yet lacked an MIT open-source desktop workspace uniting plain Markdown folders, native Tasks and Calendar, local agents, and cross-platform encrypted sync. Noura fills that gap in fast native Rust.',
		setupNote: 'Typical Linux setup',
		plugins: ['Tasks', 'Projects', 'Calendar', 'Chat', 'Orbs'],
		syncSummary:
			'Free hosted E2EE sync (100 MB, unlimited devices) or self-hosted MIT sync server',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Noura native Calendar and Tasks interface running from plain Markdown workspace files',
		},
		workflowsHeading: ['Built the Linux way:', 'native binary and plain files.'],
		workflowsIntro:
			'Lightweight native Rust performance paired with open directories that stay compatible with Neovim, Helix, VS Code, and Git.',
		workflows: [
			{
				title: 'Free native Tasks, Calendar, and Orbs on Linux',
				body: 'Toggle built-in Tasks, Projects, Calendar, Chat, and Orbs directly in any folder instead of gluing separate scripts and apps together.',
			},
			{
				title: 'Fast Rust binary with low memory use',
				body: 'Compiled natively in Rust so switching folders, filtering tasks, and searching notes stay instant with far less RAM than web-wrapped desktop apps.',
			},
			{
				title: 'Sync across Linux, macOS, and Windows',
				body: 'Keep your Linux workstation and laptop aligned with Free end-to-end encrypted hosted sync, or self-host the MIT sync server on your own Linux box.',
			},
			{
				title: 'Plain Markdown folders for any editor',
				body: 'Edit notes in Neovim, Helix, or VS Code and track changes in Git. Delete the local search cache anytime and Noura rebuilds state straight from disk.',
			},
		],
		stepsHeading: ['Start on Linux', 'in two minutes.'],
		steps: [
			{
				title: 'Open any Markdown folder',
				body: 'Download the native Linux release or build from MIT source and point Noura at a local directory.',
			},
			{
				title: 'Switch on the plugins you want',
				body: 'Enable Tasks, Calendar, Projects, Chat, or Orbs per folder while leaving simple note directories untouched.',
			},
			{
				title: 'Pick Free E2EE or self-hosted sync',
				body: 'Sync unlimited devices on Free (100 MB), Standard ($4/mo yearly), or run the MIT sync server on your own machine.',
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
				title: 'Native speed on local files',
				body: 'Runs offline directly from your filesystem with low memory overhead and fast search.',
			},
		],
		faqs: [
			{
				question: 'Why does Noura focus so strongly on Linux?',
				answer:
					'Noura started on Linux because free MIT open-source desktop apps pairing plain Markdown folders with native Tasks, Calendar, agents, and multi-device sync were missing there.',
			},
			{
				question: 'Can I self-host Noura sync on my own Linux server?',
				answer:
					'Yes. The MIT-licensed sync server runs on your own Linux hardware and stores end-to-end encrypted data only.',
			},
			{
				question: 'Can I edit the same Markdown notes from Neovim or Vim?',
				answer:
					'Yes. Noura watches external filesystem changes, preserves unchanged notes byte-for-byte, and tracks moves with stable object IDs.',
			},
		],
		related: ['developers', 'privacy', 'local-ai'],
	},
};

const fr: Record<SolutionSlug, SolutionDetailData> = {
	'small-business': {
		slug: 'small-business',
		name: 'Petites entreprises et équipes',
		shortSummary:
			'Cerveau d’entreprise Markdown ouvert, Orbs et synchro chiffrée jusqu’à 20.',
		title: 'Cerveau partagé et espace ouvert pour petites équipes · Noura',
		description:
			'Pilotez votre entreprise depuis un espace Markdown ouvert que votre équipe et vos agents IA possèdent. Tableaux, tâches, calendrier, Orbs et synchro chiffrée jusqu’à 20 membres dès 4\u00a0$\u00a0US/mois annuel.',
		category: 'Profils',
		heading: ['Un cerveau partagé', 'à votre équipe et vos agents.'],
		intro:
			'Les suites infonuagiques fermées dispersent cahiers clients, tableaux, comptes rendus et mémoire d’agents derrière des frais par siège et des bases propriétaires. Noura réunit toute votre entreprise dans un seul dossier Markdown synchronisé de bout en bout jusqu’à 20 membres dès 4\u00a0$\u00a0US par mois en facturation annuelle, ou auto-hébergé gratuitement sous licence MIT.',
		setupNote: 'Espace d’entreprise type',
		plugins: ['Projets', 'Tâches', 'Calendrier', 'Chat', 'Orbs', 'Transcription'],
		syncSummary:
			'Standard (4\u00a0$\u00a0US/mois annuel, 1\u00a0Go, 20 membres) ou Plus (8\u00a0$\u00a0US/mois annuel, 10 espaces, jusqu’à 100\u00a0Go)',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tâches de projet d’équipe groupées par date d’échéance dans Noura',
		},
		workflowsHeading: [
			'Remplacez les silos fermés',
			'par un dossier ouvert.',
		],
		workflowsIntro:
			'Gardez documents d’entreprise, tâches, horaires, transcriptions et routines autonomes sur les mêmes fichiers Markdown.',
		workflows: [
			{
				title: 'Transcriptions d’appels converties en tâches',
				body: 'Enregistrez vos appels localement, gardez une transcription Markdown près des cahiers clients et laissez le Chat ou un Orb transformer les questions ouvertes en tâches assignées.',
			},
			{
				title: 'Orbs planifiés sans taxe en crédits',
				body: 'Lancez des Orbs les matins de semaine pour signaler les retards, préparer les bilans et mettre à jour vos documents avec les clés API autorisées ou Ollama.',
			},
			{
				title: 'Conçu pour grandir par extensions modulaires',
				body: 'Démarrez avec Tâches, Projets, Calendrier, Voix, Chat et Orbs. Demandez au Chat de bâtir des extensions internes hors ligne, sur une base prête à accueillir à terme des extensions de communication d’équipe dans le même dossier.',
			},
			{
				title: 'Synchro à connaissance nulle ou auto-hébergement MIT',
				body: 'Chaque poste chiffre les fichiers avant l’envoi afin que nos serveurs ne lisent jamais vos dossiers clients. Un seul forfait propriétaire Standard (4\u00a0$\u00a0US/mois annuel) ou Plus (8\u00a0$\u00a0US/mois annuel) couvre jusqu’à 20 membres, ou auto-hébergez gratuitement.',
			},
		],
		stepsHeading: ['Démarrez un espace d’équipe', 'en un après-midi.'],
		steps: [
			{
				title: 'Organiser vos espaces clients ou internes',
				body: 'Utilisez un espace partagé sur Standard ou séparez jusqu’à 10 clients sur Plus, chacun avec ses membres et ses extensions.',
			},
			{
				title: 'Brancher votre fournisseur d’IA et vos Orbs',
				body: 'Rangez les clés API dans le trousseau du système et décrivez en Markdown vos Orbs matinaux pour les bilans et suivis d’appels.',
			},
			{
				title: 'Inviter jusqu’à 20 coéquipiers',
				body: 'Activez la synchronisation chiffrée où les membres invités participent gratuitement, ou déployez le serveur MIT chez vous.',
			},
		],
		guarantees: [
			{
				value: '4\u00a0$',
				title: 'US/mois (annuel) jusqu’à 20 membres',
				body: 'Standard offre 1 espace, 1\u00a0Go et jusqu’à 20 membres à 4\u00a0$\u00a0US/mois annuel (5\u00a0$ mensuel). Les membres invités participent sans frais et utilisent le stockage du propriétaire.',
			},
			{
				value: '100\u00a0%',
				title: 'Archive d’entreprise en Markdown',
				body: 'Chaque cahier, tâche, tableau, transcription et mémoire d’agent reste en Markdown ordinaire sur vos postes, prêt à être sauvegardé ou déplacé.',
			},
		],
		faqs: [
			{
				question: 'Pouvons-nous séparer les espaces par client ou service\u00a0?',
				answer:
					'Oui. Plus (8\u00a0$\u00a0US/mois annuel) inclut 10 espaces synchronisés avec 10\u00a0Go et une option 100\u00a0Go (16\u00a0$\u00a0US/mois annuel). En local, le nombre d’espaces est illimité.',
			},
			{
				question: 'Les coéquipiers invités doivent-ils payer un siège\u00a0?',
				answer:
					'Non. Rejoindre l’espace de quelqu’un d’autre est gratuit sur les trois forfaits et compte dans le stockage du propriétaire. Un propriétaire sur Standard ou Plus peut inviter jusqu’à 20 membres.',
			},
			{
				question: 'Pouvons-nous auto-héberger la synchro sur nos propres serveurs\u00a0?',
				answer:
					'Oui. Le serveur de synchronisation sous licence MIT tourne sur votre propre infrastructure à 0\u00a0$ de licence et ne stocke que des données chiffrées.',
			},
		],
		related: ['ai-agents', 'team-projects', 'privacy'],
	},
	'ai-agents': {
		slug: 'ai-agents',
		name: 'Agents IA autonomes',
		shortSummary:
			'Planifiez des Orbs en bac à sable sur votre espace Markdown sans taxe IA.',
		title: 'Agents IA autonomes (Orbs) sur Markdown local · Noura',
		description:
			'Déléguez bilans matinaux, création de tâches, surveillance de dossiers et appels d’outils externes via Code Mode MCP à des Orbs en bac à sable sur votre espace Markdown sans taxe en crédits.',
		category: 'Usages',
		heading: ['Déléguez le travail récurrent', 'à des agents IA isolés.'],
		intro:
			'Confiez bilans quotidiens, triage de tâches, suivis de réunions et surveillance de dossiers à des Orbs définis en simples fichiers Markdown. Ils tournent sur votre espace local dans un bac à sable système, appellent vos outils externes à la demande via Code Mode MCP, attendent une approbation signée avant tout geste risqué et ne portent aucune taxe en crédits IA.',
		setupNote: 'Flux d’agents autonomes',
		plugins: ['Orbs', 'Chat', 'Tâches', 'Projets', 'Calendrier'],
		syncSummary:
			'Gratuit en local avec vos clés API ou Ollama; compatible avec tout forfait d’équipe',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'Espace Noura montrant un agent IA créant des tâches et mettant à jour des notes de projet',
		},
		workflowsHeading: ['Routines proactives,', 'vérifiables à chaque étape.'],
		workflowsIntro:
			'Gardez consignes d’agents, horaires et mémoire persistante en fichiers Markdown ordinaires juste à côté du travail qu’ils suivent.',
		workflows: [
			{
				title: 'Bilans matinaux et surveillance de dossiers',
				body: 'Planifiez des Orbs pour passer en revue tâches et calendrier à 8\u00a0h, ou déclenchez-les dès qu’une transcription arrive dans un dossier. Ils créent des tâches, mettent à jour les documents et gardent leur mémoire en Markdown.',
			},
			{
				title: 'Outils externes à la demande via Code Mode MCP',
				body: 'Reliez Orbs et Chat à vos outils externes par Code Mode MCP sortant. Les agents découvrent et appellent un outil seulement quand une étape l’exige au lieu de gonfler chaque requête de schémas géants.',
			},
			{
				title: 'Bac à sable système et approbations signées',
				body: 'Chaque commande shell tourne dans un bac à sable système avec suivi de contamination. Avant de supprimer des fichiers, d’écrire hors périmètre ou de joindre un nouveau site externe, l’Orb pause pour votre approbation signée sur ordinateur ou téléphone.',
			},
			{
				title: 'Vos propres modèles, zéro taxe en crédits',
				body: 'Branchez vos clés pour plus de 300 fournisseurs gardées dans le trousseau du système, connectez ChatGPT Plus ou Pro ou exécutez Ollama hors ligne. Noura n’ajoute aucune marge et ne vend aucun forfait de crédits.',
			},
		],
		stepsHeading: ['Mettez votre premier Orb', 'au travail en quelques minutes.'],
		steps: [
			{
				title: 'Définir un Orb en Markdown',
				body: 'Écrivez l’objectif de la routine, son horaire ou dossier surveillé et la liste exacte des outils autorisés dans un fichier Markdown de votre espace.',
			},
			{
				title: 'Connecter votre modèle et vos outils externes',
				body: 'Ajoutez une clé API dans le trousseau du système ou choisissez Ollama en local, puis branchez les outils Code Mode MCP requis.',
			},
			{
				title: 'Réviser les exécutions et approuver les gestes sensibles',
				body: 'Laissez les Orbs préparer bilans et mises à jour courantes tout en validant les actions destructrices ou externes depuis votre ordinateur ou votre téléphone.',
			},
		],
		guarantees: [
			{
				value: '0\u00a0$',
				title: 'Marge en crédits IA chez Noura',
				body: 'Utilisez le Chat et les Orbs avec vos clés API, ChatGPT Plus ou Pro ou Ollama sans frais par action.',
			},
			{
				value: 'Local',
				title: 'Bac à sable système et autorisations signées',
				body: 'Les commandes s’exécutent dans un bac à sable sur votre machine, les secrets restent dans votre trousseau et les étapes risquées attendent votre approbation signée.',
			},
		],
		faqs: [
			{
				question: 'Quelle est la différence entre les Orbs et le Chat interactif\u00a0?',
				answer:
					'Le Chat est votre espace interactif pour les questions en direct, les éditions, le travail en ligne de commande et la création hors ligne de nouvelles extensions. Les Orbs sont des agents autonomes décrits en Markdown qui se déclenchent selon un horaire ou un changement de fichier, gardent une mémoire Markdown persistante et pausent devant des approbations signées.',
			},
			{
				question: 'Comment Noura encadre-t-il les commandes autonomes\u00a0?',
				answer:
					'Chaque Orb ne peut appeler que les outils listés dans son fichier et lance ses commandes dans un bac à sable système avec protection contre la contamination. Supprimer des fichiers, sortir du périmètre ou contacter un nouvel hôte exige votre validation explicite sur ordinateur ou mobile.',
			},
			{
				question: 'Puis-je exécuter des Orbs hors ligne sans payer de jetons infonuagiques\u00a0?',
				answer:
					'Oui. Pointez Noura vers Ollama sur votre ordinateur pour que vos Orbs lisent votre dossier Markdown et terminent leurs routines en local sans trafic réseau.',
			},
		],
		related: ['small-business', 'local-ai', 'developers'],
	},
	'team-projects': {
		slug: 'team-projects',
		name: 'Projets d’équipe',
		shortSummary:
			'Reliez cahiers des charges, tableaux, Orbs et synchro chiffrée.',
		title: 'Projets d’équipe et tableaux partagés en Markdown · Noura',
		description:
			'Gardez cahiers clients, tableaux de projet, échéances, Orbs de suivi et synchronisation chiffrée de bout en bout dans un dossier Markdown ouvert jusqu’à 20 membres.',
		category: 'Usages',
		heading: ['Du brief de départ', 'au projet livré.'],
		intro:
			'Quand les spécifications vivent dans un outil et les tableaux dans un autre, le contexte se copie deux fois et vieillit vite. Réunissez cahiers, tâches, tableaux et Orbs matinaux dans le même dossier Markdown chiffré.',
		setupNote: 'Configuration projet d’équipe',
		plugins: ['Projets', 'Tâches', 'Calendrier', 'Chat', 'Orbs'],
		syncSummary:
			'Standard (4\u00a0$\u00a0US/mois annuel) ou Plus (8\u00a0$\u00a0US/mois annuel), jusqu’à 20 membres',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tâches d’équipe groupées par échéance avec panneau de détail ouvert',
		},
		workflowsHeading: ['Un seul dossier ouvert', 'pour cadrer et livrer.'],
		workflowsIntro:
			'Offrez à chaque coéquipier et à chaque agent les mêmes fichiers, tableaux et échéances sans dupliquer le contexte.',
		workflows: [
			{
				title: 'Cahiers reliés directement aux tâches',
				body: 'Transformez les points ouverts d’un brief en livrables datés, manuellement ou en demandant au Chat de les extraire dans Tâches.',
			},
			{
				title: 'Listes d’échéances et tableaux sur la même source',
				body: 'Passez des listes par échéance au calendrier et aux tableaux de projet appuyés sur les mêmes fichiers Markdown.',
			},
			{
				title: 'Bilans matinaux automatisés',
				body: 'Programmez un Orb chaque matin de semaine pour relever les livrables en retard, résumer les changements de la veille et préparer le point d’équipe.',
			},
			{
				title: 'Synchro chiffrée jusqu’à 20 membres',
				body: 'Collaborez sur macOS, Windows et Linux sous un seul forfait propriétaire où les membres invités participent gratuitement.',
			},
		],
		stepsHeading: ['Lancez un tableau partagé', 'en quelques minutes.'],
		steps: [
			{
				title: 'Activer Projets, Tâches et Calendrier',
				body: 'Réglez les extensions intégrées une fois pour l’espace partagé afin que chaque membre reçoive les mêmes vues et outils IA.',
			},
			{
				title: 'Rédiger le brief et attacher les livrables',
				body: 'Écrivez la note de démarrage en Markdown, reliez tâches et échéances et ajoutez au besoin un Orb de suivi hebdomadaire.',
			},
			{
				title: 'Activer la synchro chiffrée',
				body: 'Invitez jusqu’à 20 coéquipiers sur Standard ou Plus, ou hébergez le serveur MIT à l’interne.',
			},
		],
		guarantees: [
			{
				value: '20',
				title: 'Membres par espace synchronisé',
				body: 'Inclus avec Standard (4\u00a0$\u00a0US/mois annuel) et Plus (8\u00a0$\u00a0US/mois annuel), sans frais pour les membres invités.',
			},
			{
				value: '10',
				title: 'Espaces synchronisés sur Plus',
				body: 'Séparez comptes clients ou services avec 10\u00a0Go (ou 100\u00a0Go) de stockage chiffré de bout en bout.',
			},
		],
		faqs: [
			{
				question: 'Tous les membres doivent-ils utiliser le même système\u00a0?',
				answer:
					'Non. L’équipe peut mêler macOS, Windows et Linux dans le même espace synchronisé.',
			},
			{
				question:
					'Que se passe-t-il si deux personnes modifient un fichier ensemble\u00a0?',
				answer:
					'Noura suit les révisions de fichiers et affiche les modifications qui se chevauchent pour révision sans jamais écraser en silence.',
			},
			{
				question: 'Pouvons-nous auto-héberger au lieu de choisir un forfait hébergé\u00a0?',
				answer:
					'Oui. Déployez le serveur de synchronisation libre sous licence MIT sur votre propre serveur à 0\u00a0$ de licence.',
			},
		],
		related: ['small-business', 'ai-agents', 'privacy'],
	},
	'local-ai': {
		slug: 'local-ai',
		name: 'IA locale et MCP',
		shortSummary:
			'Ollama, clés dans le trousseau, Chat, Orbs et MCP bidirectionnel.',
		title: 'IA locale avec Ollama, Chat, Orbs et MCP bidirectionnel · Noura',
		description:
			'Exécutez Ollama localement, gardez vos clés API dans le trousseau du système, déléguez aux Orbs isolés, créez des extensions hors ligne dans le Chat et utilisez MCP dans les deux sens.',
		category: 'Usages',
		heading: ['L’IA selon vos règles.', 'Clés gardées dans votre trousseau.'],
		intro:
			'Exécutez Ollama hors ligne sur votre machine, branchez vos clés API pour plus de 300 fournisseurs ou connectez-vous avec ChatGPT Plus ou Pro. Gardez vos secrets dans le trousseau du système, joignez vos outils externes via Code Mode MCP et ouvrez votre dossier Markdown à vos agents de code de confiance grâce au serveur MCP intégré.',
		setupNote: 'Configuration IA et MCP',
		plugins: ['Chat', 'Orbs', 'Tâches', 'Projets'],
		syncSummary:
			'Fonctionne entièrement hors ligne avec Ollama ou avec tout forfait de synchro',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'Clavardage IA dans Noura lisant les tâches et mettant à jour le dossier',
		},
		workflowsHeading: ['Des limites claires', 'pour chaque appel IA.'],
		workflowsIntro:
			'Chaque modèle, outil et règle d’approbation rend explicite ce qui reste sur votre poste et ce qui part vers votre fournisseur.',
		workflows: [
			{
				title: '100\u00a0% local avec Ollama',
				body: 'Pointez le Chat et les Orbs vers Ollama sur votre machine afin que notes, tâches et requêtes restent hors ligne sur votre matériel.',
			},
			{
				title: 'Plus de 300 fournisseurs et ChatGPT Plus ou Pro',
				body: 'Branchez OpenAI, Anthropic, Google Gemini, Mistral, DeepSeek, xAI et des centaines d’autres, ou connectez ChatGPT. La recherche web cite ses sources sans clé en plus et Noura n’ajoute aucune marge.',
			},
			{
				title: 'Chat interactif et création d’extensions hors ligne',
				body: 'Utilisez le Chat sur votre dossier pour modifier des fichiers, lancer des commandes isolées ou décrire un outil manquant et compiler hors ligne une nouvelle extension isolée sans prérequis développeur.',
			},
			{
				title: 'MCP bidirectionnel pour vos outils ouverts',
				body: 'Code Mode MCP sortant permet au Chat et aux Orbs d’appeler des outils externes à la demande sans saturer les requêtes. Le serveur MCP entrant ouvre votre dossier Noura à vos agents de code de confiance.',
			},
		],
		stepsHeading: ['Branchez l’IA', 'en protégeant vos clés.'],
		steps: [
			{
				title: 'Choisir Ollama ou ajouter une clé API',
				body: 'Les clés sont rangées dans le trousseau macOS, Windows ou Linux, jamais dans les fichiers de votre espace.',
			},
			{
				title: 'Choisir votre niveau d’approbation',
				body: 'Activez Ask dans le Chat pour confirmer chaque édition pendant vos essais, ou gardez Auto et validez les gestes destructeurs, hors périmètre ou externes. Les Orbs pausent devant des approbations signées.',
			},
			{
				title: 'Relier MCP sortant ou entrant',
				body: 'Ajoutez des serveurs Code Mode MCP pour le Chat et les Orbs, ou copiez la configuration MCP entrante pour vos agents de code de confiance.',
			},
		],
		guarantees: [
			{
				value: 'OS',
				title: 'Trousseau du système',
				body: 'Les clés API ne s’écrivent jamais dans vos fichiers, caches locaux, journaux de diagnostic ou instantanés de synchro.',
			},
			{
				value: '300+',
				title: 'Fournisseurs, Ollama et ChatGPT',
				body: 'Changez de modèle ou passez hors ligne à tout moment sans toucher une seule note Markdown.',
			},
		],
		faqs: [
			{
				question: 'Noura voit-il mes clés API ou vend-il des crédits IA\u00a0?',
				answer:
					'Non. Les clés restent dans le trousseau de votre système, vos requêtes vont directement au fournisseur choisi ou à Ollama, et Noura n’ajoute aucune marge.',
			},
			{
				question: 'L’historique du Chat et la mémoire des Orbs sont-ils dans l’espace\u00a0?',
				answer:
					'Oui. Les échanges du Chat comme la mémoire persistante des Orbs s’enregistrent en fichiers Markdown lisibles dans votre dossier.',
			},
			{
				question: 'Les clients MCP entrants demandent-ils confirmation à chaque action\u00a0?',
				answer:
					'Non. Le serveur MCP entrant exécute les appels sans invite\u00a0: ne connectez que des agents et outils de confiance.',
			},
		],
		related: ['ai-agents', 'developers', 'privacy'],
	},
	developers: {
		slug: 'developers',
		name: 'Développeurs et bâtisseurs IA',
		shortSummary:
			'Markdown prêt pour Git, MCP bidirectionnel et extensions WebAssembly.',
		title: 'Espace Markdown ouvert, MCP bidirectionnel et extensions Wasm · Noura',
		description:
			'Travaillez avec des dossiers Markdown compatibles Git, MCP bidirectionnel (Code Mode sortant et serveur entrant), des extensions WebAssembly en Rust ou TypeScript et un serveur MIT.',
		category: 'Profils',
		heading: ['Fichiers prêts pour Git.', 'MCP bidirectionnel et Wasm intégrés.'],
		intro:
			'Modifiez spécifications et tâches dans Neovim, VS Code ou des scripts pendant que Noura surveille le disque. Reliez vos agents de code au serveur MCP intégré, donnez au Chat et aux Orbs accès à vos outils via Code Mode MCP et bâtissez des extensions WebAssembly en Rust, TypeScript ou directement dans le Chat.',
		setupNote: 'Espace développeur type',
		plugins: ['Chat', 'Orbs', 'Tâches', 'Projets', 'Extensions sur mesure'],
		syncSummary:
			'Git, synchro Plus ou serveur MIT auto-hébergé sur votre infrastructure',
		visual: { kind: 'part', name: 'mcp' },
		workflowsHeading: ['Fichiers ouverts, noyau partagé,', 'extensions isolées.'],
		workflowsIntro:
			'L’application de bureau, les extensions WebAssembly et le serveur MCP intégré appellent les mêmes services Rust sur votre dossier local.',
		workflows: [
			{
				title: 'Éditeurs externes et diffs Git propres',
				body: 'Spécifications, notes, tâches et fichiers d’agents restent en Markdown ordinaire sur le disque. Éditez depuis tout terminal ou IDE pendant que Noura recharge le disque et signale les conflits.',
			},
			{
				title: 'Serveur MCP entrant et Code Mode MCP sortant',
				body: 'Ouvrez votre espace aux agents de code externes grâce au serveur MCP intégré (`noura mcp`), et laissez le Chat et les Orbs appeler des outils MCP externes à la demande sans saturer le contexte.',
			},
			{
				title: 'Extensions WebAssembly en Rust ou TypeScript',
				body: 'Créez des vues natives et outils d’agents isolés avec le SDK Rust ou le kit TypeScript sous permissions explicites, ou demandez au Chat de compiler et préparer une extension hors ligne.',
			},
			{
				title: 'Application et serveur de synchro sous licence MIT',
				body: 'Inspectez le client de bureau, l’hôte d’extensions et le serveur de synchro chiffrée sur GitHub, compilez depuis les sources ou auto-hébergez chez vous.',
			},
		],
		stepsHeading: ['Étendez et automatisez', 'en quelques minutes.'],
		steps: [
			{
				title: 'Ouvrir un dépôt ou dossier projet',
				body: 'Gardez notes d’architecture, journaux de décisions et tâches versionnés juste à côté du code source.',
			},
			{
				title: 'Connecter MCP dans les deux sens',
				body: 'Copiez la configuration MCP entrante pour vos agents de code de confiance et ajoutez vos serveurs Code Mode MCP pour le Chat et les Orbs.',
			},
			{
				title: 'Publier une extension WebAssembly',
				body: 'Développez en Rust ou TypeScript avec les SDK officiels, ou décrivez l’outil dans le Chat pour en compiler un hors ligne.',
			},
		],
		guarantees: [
			{
				value: 'MIT',
				title: 'Application, SDK et serveur libres',
				body: 'L’application de bureau, le lecteur de format de fichiers, les SDK d’extensions et le serveur de synchro chiffrée sont sous licence MIT.',
			},
			{
				value: 'Wasm',
				title: 'Frontière de capacités isolées',
				body: 'Chaque extension intégrée ou tierce tourne dans un bac à sable WebAssembly avec permissions approuvées sans jamais toucher aux secrets du système.',
			},
		],
		faqs: [
			{
				question: 'Puis-je placer un espace Noura dans un dépôt Git\u00a0?',
				answer:
					'Oui. Notes, tâches, projets, fichiers d’Orbs et configuration d’espace sont des fichiers texte conçus pour des diffs clairs et le suivi de version.',
			},
			{
				question: 'Comment fonctionnent les permissions et les tests d’extensions\u00a0?',
				answer:
					'Chaque extension déclare ses capacités et tourne dans un bac à sable WebAssembly. Les SDK TypeScript et Rust incluent un harnais de test local appuyé sur les mêmes services que l’application.',
			},
			{
				question: 'Puis-je compiler Noura depuis les sources\u00a0?',
				answer:
					'Oui. Installez la chaîne Rust épinglée dans le dépôt, compilez les extensions WebAssembly incluses et lancez le binaire de bureau directement depuis les sources.',
			},
		],
		related: ['ai-agents', 'local-ai', 'linux'],
	},
	solo: {
		slug: 'solo',
		name: 'Autonomes et recherche',
		shortSummary:
			'Second cerveau Markdown durable avec voix locale et Orbs personnels.',
		title: 'Second cerveau ouvert pour travailleurs autonomes et recherche · Noura',
		description:
			'Bâtissez une archive de recherche durable avec PDF, notes Markdown, dictée vocale hors ligne et Orbs personnels sans enfermement fournisseur.',
		category: 'Profils',
		heading: ['Un second cerveau personnel', 'lisible dans dix ans.'],
		intro:
			'Gardez articles, longs brouillons, horaires et routines personnelles dans un dossier Markdown que vous sauvegardez avec Time Machine, rsync ou Git. Dictez hors ligne et laissez des Orbs personnels gérer bilans matinaux et triage sur vos fichiers.',
		setupNote: 'Espace autonome type',
		plugins: ['Tâches', 'Calendrier', 'Dictée', 'Chat', 'Orbs'],
		syncSummary:
			'Hors ligne (sans compte) ou synchro chiffrée Gratuite / Standard entre vos ordinateurs',
		visual: { kind: 'part', name: 'calendar-day' },
		workflowsHeading: ['Écriture calme,', 'prête pour des agents personnels.'],
		workflowsIntro:
			'Gardez les tableaux d’équipe masqués quand vous travaillez seul afin que votre dossier reste centré sur la lecture, l’écriture et la planification.',
		workflows: [
			{
				title: 'PDF de référence près de vos notes de synthèse',
				body: 'Ouvrez articles PDF et images dans des onglets à côté de vos brouillons Markdown dans le même dossier.',
			},
			{
				title: 'Dictée vocale hors ligne mains libres',
				body: 'Téléchargez des modèles vocaux locaux pour dicter dans Noura ou coller le texte reconnu directement dans vos autres logiciels.',
			},
			{
				title: 'Orbs personnels pour bilans et triage',
				body: 'Programmez un Orb matinal pour relever tâches ouvertes et notes de lecture, ou gardez l’IA 100\u00a0% locale avec Ollama sur votre matériel.',
			},
			{
				title: 'Recherche locale rapide sans enfermement',
				body: 'Retrouvez citations et articles en millisecondes. Supprimez le cache de recherche local en tout temps\u00a0: Noura le reconstruit directement depuis vos fichiers Markdown.',
			},
		],
		stepsHeading: ['Partez de votre dossier', 'de notes existant.'],
		steps: [
			{
				title: 'Ouvrir votre dossier d’archives',
				body: 'Pointez Noura vers un répertoire existant de notes Markdown et de PDF sans migrer vers un coffre propriétaire.',
			},
			{
				title: 'Garder seulement les extensions utiles',
				body: 'Activez Dictée, Tâches, Calendrier, Chat ou Orbs tout en laissant les modules inutilisés éteints.',
			},
			{
				title: 'Sauvegarder ou synchroniser à votre guise',
				body: 'Continuez avec Time Machine, rsync ou Git en local, ou activez la synchro chiffrée Gratuite ou Standard entre vos postes.',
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
				title: 'Fichiers Markdown portables',
				body: 'Chaque note, tâche et fichier de mémoire d’agent demeure du Markdown standard lisible dans tout éditeur.',
			},
		],
		faqs: [
			{
				question: 'Puis-je ouvrir un dossier de notes Markdown existant\u00a0?',
				answer:
					'Oui. Ouvrez directement votre dossier actuel comme espace Noura sans convertir ni déplacer vos fichiers.',
			},
			{
				question: 'Noura modifie-t-il des notes que je ne fais que consulter\u00a0?',
				answer:
					'Non. Ouvrir, lire et fermer une note inchangée la laisse identique octet pour octet sur le disque.',
			},
			{
				question: 'Puis-je utiliser l’IA et la dictée sans trafic infonuagique\u00a0?',
				answer:
					'Oui. Associez des modèles Ollama locaux dans les réglages IA à des modèles vocaux téléchargés sur votre appareil.',
			},
		],
		related: ['ai-agents', 'local-ai', 'voice-workflows'],
	},
	'voice-workflows': {
		slug: 'voice-workflows',
		name: 'Dictée et réunions locales',
		shortSummary:
			'Dictez hors ligne, transcrivez en local et déclenchez un Orb après l’appel.',
		title: 'Dictée vocale hors ligne et transcription locale · Noura',
		description:
			'Dictez vos notes localement, captez microphone et audio système sur votre ordinateur sans robot dans vos appels et déclenchez des Orbs pour convertir vos transcriptions Markdown en tâches.',
		category: 'Usages',
		heading: ['Captez la voix en local.', 'Convertissez les appels en tâches.'],
		intro:
			'Évitez les robots externes dans vos appels. Captez microphone et audio système avec des modèles vocaux sur votre ordinateur, dictez dans n’importe quelle application et laissez un Orb transformer les transcriptions Markdown en décisions et tâches.',
		setupNote: 'Configuration voix et agents',
		plugins: ['Dictée', 'Transcription', 'Orbs', 'Tâches'],
		syncSummary:
			'Les modèles vocaux restent sur l’appareil; les transcriptions Markdown se synchronisent au choix',
		visual: { kind: 'part', name: 'plugins' },
		workflowsHeading: ['De la parole', 'aux tâches Markdown assignées.'],
		workflowsIntro:
			'La capture audio et la reconnaissance vocale tournent directement sur votre ordinateur afin que vos enregistrements restent sous votre contrôle.',
		workflows: [
			{
				title: 'Dicter dans Noura ou dans d’autres applications',
				body: 'Dictez des brouillons rapides dans vos notes Markdown ou collez le texte reconnu dans vos courriels et messageries.',
			},
			{
				title: 'Capter microphone et audio système',
				body: 'Transcrivez les deux côtés d’un appel client, d’une entrevue ou d’un cours avec des modèles locaux sans robot tiers.',
			},
			{
				title: 'Suivis automatiques par Orb après la réunion',
				body: 'Déclenchez un Orb sitôt la transcription terminée pour résumer les décisions, mettre à jour les notes de projet et créer les tâches en Markdown.',
			},
			{
				title: 'Stockage local des modèles vocaux',
				body: 'Les modèles téléchargés et préférences de microphone restent dans les données locales de l’appareil, à part de vos dossiers synchronisés.',
			},
		],
		stepsHeading: ['Transcrivez', 'sans robot externe dans vos appels.'],
		steps: [
			{
				title: 'Activer Dictée et Transcription',
				body: 'Allumez les deux extensions vocales dans Settings > Plugins pour les espaces qui en ont besoin.',
			},
			{
				title: 'Télécharger un modèle vocal local',
				body: 'Choisissez un modèle dans le catalogue intégré directement sur votre poste.',
			},
			{
				title: 'Relier un Orb de suivi',
				body: 'Configurez un Orb pour surveiller les transcriptions terminées et extraire les actions dans Tâches.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Robot rejoignant vos appels',
				body: 'Capture locale par microphone et audio système sans participant tiers dans vos réunions.',
			},
			{
				value: 'Local',
				title: 'Moteur vocal sur l’appareil',
				body: 'La reconnaissance tourne hors ligne sur votre machine et enregistre des transcriptions Markdown ordinaires.',
			},
		],
		faqs: [
			{
				question: 'Les modèles vocaux comptent-ils dans mon stockage synchronisé\u00a0?',
				answer:
					'Non. Modèles vocaux et réglages audio restent dans le dossier local d’application de votre ordinateur, à part des espaces synchronisés.',
			},
			{
				question: 'Un Orb peut-il résumer mes transcriptions entièrement hors ligne\u00a0?',
				answer:
					'Oui. Associez Transcription à des modèles Ollama locaux afin que ni l’audio brut ni le texte ne quittent votre ordinateur.',
			},
			{
				question: 'La dictée fonctionne-t-elle hors de Noura\u00a0?',
				answer:
					'Oui. Noura colle le texte dicté directement dans d’autres applications de votre bureau.',
			},
		],
		related: ['ai-agents', 'small-business', 'local-ai'],
	},
	privacy: {
		slug: 'privacy',
		name: 'Propriété et confidentialité',
		shortSummary:
			'Markdown local, autorisations d’agents signées et synchro chiffrée.',
		title: 'Propriété des fichiers, bac à sable IA et synchro chiffrée · Noura',
		description:
			'Des fichiers Markdown ordinaires à vous sur disque, aucune télémétrie dans l’application, comptage sans témoins, agents en bac à sable avec approbations signées et synchro chiffrée MIT.',
		category: 'Confiance',
		heading: ['Des fichiers simples en premier.', 'Synchro chiffrée au choix.'],
		intro:
			'Toutes les fonctions locales tournent hors ligne sans nos serveurs. Votre espace est un dossier de fichiers Markdown sur disque, les agents IA travaillent en bac à sable système avec approbations signées et la synchro facultative chiffre tout avant l’envoi.',
		setupNote: 'Garanties fondamentales',
		plugins: ['Valable avec toute combinaison d’extensions'],
		syncSummary:
			'Synchro hébergée E2EE facultative ou serveur MIT auto-hébergé',
		visual: { kind: 'part', name: 'file-tree' },
		workflowsHeading: ['Pensé pour la propriété', 'permanente de vos fichiers.'],
		workflowsIntro:
			'Ces garanties s’appliquent à l’application de bureau, aux extensions WebAssembly, au Chat, aux Orbs, au MCP et à la synchronisation.',
		workflows: [
			{
				title: 'Fichiers Markdown simples sur votre disque',
				body: 'Chaque note, tâche, projet, transcription et mémoire d’agent reste un fichier Markdown ordinaire que vous pouvez sauvegarder, comparer ou modifier ailleurs.',
			},
			{
				title: 'Agents en bac à sable et clés dans le trousseau',
				body: 'Les Orbs lancent leurs commandes dans un bac à sable système et attendent une approbation signée avant toute action risquée ou externe. Vos clés API restent dans votre trousseau.',
			},
			{
				title: 'Synchronisation chiffrée de bout en bout',
				body: 'Chaque appareil chiffre les fichiers localement avant l’envoi. Les serveurs hébergés ne conservent que des données chiffrées et ne peuvent lire votre espace.',
			},
			{
				title: 'Zéro télémétrie dans l’app et licence MIT',
				body: 'L’application n’envoie aucune analytique ni suivi de plantage, et noura.app compte les visites sans témoins. Auditez le client et le serveur de synchro sur GitHub sous licence MIT.',
			},
		],
		stepsHeading: ['Vérifiez la propriété', 'directement sur votre poste.'],
		steps: [
			{
				title: 'Inspecter votre dossier de travail',
				body: 'Ouvrez n’importe quelle note, tâche, projet ou fichier d’Orb dans TextEdit, Bloc-notes ou Vim et voyez du Markdown standard.',
			},
			{
				title: 'Garder des sauvegardes externes en tout temps',
				body: 'Copiez votre dossier avec Time Machine, rsync ou Git, et supprimez le cache de recherche local sans perdre un seul fichier.',
			},
			{
				title: 'Auditer ou auto-héberger la synchro',
				body: 'Consultez le client et le serveur de synchronisation sur GitHub sous licence MIT, ou hébergez la synchro sur votre propre matériel.',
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
				body: 'Lisez, auditez, modifiez et auto-hébergez sans dépendance à un serveur propriétaire.',
			},
		],
		faqs: [
			{
				question:
					'Noura peut-il lire mon espace si j’active la synchro hébergée\u00a0?',
				answer:
					'Non. Vos appareils chiffrent les fichiers avant l’envoi et les clés de déchiffrement restent sur vos appareils et ceux des membres invités.',
			},
			{
				question: 'Qu’arrive-t-il si le service hébergé s’arrête un jour\u00a0?',
				answer:
					'Chaque fichier est déjà sur votre ordinateur en Markdown ordinaire, et vous pouvez auto-héberger le serveur libre sous licence MIT.',
			},
			{
				question:
					'Où consulter vos politiques juridiques et de confidentialité\u00a0?',
				answer:
					'Nos politiques de confidentialité, conditions d’utilisation et politique sur les témoins sont publiées en français, en anglais et en espagnol dans le pied de page.',
			},
		],
		related: ['small-business', 'ai-agents', 'developers'],
	},
	students: {
		slug: 'students',
		name: 'Étudiants',
		shortSummary: 'Notes de cours hors ligne, PDF, remises et synchro à 4.',
		title: 'Espace hors ligne pour étudiants et travaux d’équipe · Noura',
		description:
			'Organisez notes de cours, PDF de syllabus, dates d’examens et travaux d’équipe jusqu’à 4 personnes dans des dossiers Markdown hors ligne à 0\u00a0$ avec synchro chiffrée gratuite.',
		category: 'Profils',
		heading: ['Chaque cours dans un dossier.', 'Gratuit après le diplôme.'],
		intro:
			'Le Wi-Fi du campus coupe et le budget étudiant reste serré. Noura tourne hors ligne sur macOS, Windows et Linux pour 0\u00a0$, ouvre vos PDF de cours à côté de vos notes Markdown et vous laisse des fichiers portables des années plus tard.',
		setupNote: 'Espace étudiant type',
		plugins: ['Tâches', 'Calendrier', 'Transcription', 'Chat (facultatif)'],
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
				body: 'Ouvrez diapositives et lectures obligatoires dans un onglet voisin de vos notes Markdown, puis cherchez dans toute la session hors ligne.',
			},
			{
				title: 'Un calendrier pour examens et remises',
				body: 'Inscrivez les dates du plan de cours en tâches datées pour les voir avec vos blocs horaires en vue mois ou semaine.',
			},
			{
				title: 'Travaux d’équipe jusqu’à 4 étudiants',
				body: 'Partagez un dossier chiffré sur le forfait Gratuit (100\u00a0Mo, 4 membres) pour répartir les tâches et rédiger ensemble.',
			},
			{
				title: 'Transcription locale et IA hors ligne en option',
				body: 'Exécutez des modèles vocaux sur votre portable pour transcrire vos séances d’étude et connectez Ollama au besoin pour réviser sans envoi infonuagique.',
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
				body: 'Allumez les deux extensions dans Settings > Plugins pour voir vos examens dans les listes et le calendrier.',
			},
			{
				title: 'Partager gratuitement en équipe',
				body: 'Invitez jusqu’à 3 coéquipiers sur la synchro Gratuite pour un projet de cours, ou gardez vos cours hors ligne.',
			},
		],
		guarantees: [
			{
				value: '0\u00a0$',
				title: 'Application et synchro à 4 membres',
				body: 'L’application de bureau est gratuite pour toujours sous licence MIT. La synchro Gratuite couvre 1 espace, 100\u00a0Mo, appareils illimités et jusqu’à 4 membres.',
			},
			{
				value: '100\u00a0%',
				title: 'Fichiers Markdown à vous',
				body: 'Après la collation des grades, chaque note et PDF reste lisible dans le Finder, l’Explorateur, Git ou tout éditeur.',
			},
		],
		faqs: [
			{
				question: 'Faut-il une adresse courriel universitaire\u00a0?',
				answer:
					'Non. L’application de bureau et le forfait Gratuit sont à 0\u00a0$ pour tout le monde sans vérification scolaire.',
			},
			{
				question:
					'Noura fonctionne-t-il en classe ou dans le métro sans Internet\u00a0?',
				answer:
					'Oui. Notes, tâches, calendrier, recherche locale, modèles vocaux et Ollama tournent hors ligne sur votre portable.',
			},
			{
				question: 'Et si notre travail d’équipe dépasse 100\u00a0Mo\u00a0?',
				answer:
					'Le forfait Standard (4\u00a0$\u00a0US/mois annuel) fait passer un espace à 1\u00a0Go et jusqu’à 20 membres, et les coéquipiers invités participent gratuitement.',
			},
		],
		related: ['course-notes', 'voice-workflows', 'solo'],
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
			'Évitez d’éparpiller vos notes entre diapositives, PDF dans le navigateur et rappels sur téléphone. Gardez votre plan de cours à côté de vos notes Markdown et chaque remise sur un seul calendrier hors ligne.',
		setupNote: 'Configuration de session',
		plugins: ['Tâches', 'Calendrier', 'Transcription', 'Chat (facultatif)'],
		syncSummary:
			'Hors ligne ou synchro Gratuite entre portable et ordinateur fixe',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Calendrier Noura affichant examens et dates de remise',
		},
		workflowsHeading: ['Du plan de cours', 'à la fin de session.'],
		workflowsIntro:
			'Tout le matériel d’un trimestre reste consultable hors ligne dans un seul dossier Markdown et réutilisable ensuite.',
		workflows: [
			{
				title: 'Plans de cours dans l’onglet voisin',
				body: 'Lisez diaporamas et lectures obligatoires juste à côté de la note Markdown où vous les résumez.',
			},
			{
				title: 'Dates du syllabus converties en tâches',
				body: 'Saisissez examens, laboratoires et travaux comme tâches datées reliées à vos cours, ou demandez au Chat de les extraire.',
			},
			{
				title: 'Recherche rapide sur toute la session',
				body: 'Trouvez un théorème ou un terme dans la palette de commandes pour ouvrir la note de cours et le document associé hors ligne.',
			},
			{
				title: 'Révision par transcription locale',
				body: 'Transcrivez vos séances de révision sur votre ordinateur en Markdown ordinaire.',
			},
		],
		stepsHeading: ['Organisez une session', 'en trois étapes.'],
		steps: [
			{
				title: 'Créer un dossier par cours',
				body: 'Rangez PDF et notes hebdomadaires en sous-dossiers dans votre espace de session.',
			},
			{
				title: 'Inscrire chaque remise une fois',
				body: 'Ajoutez vos travaux avec échéance dans Tâches pour qu’ils apparaissent dans le Calendrier.',
			},
			{
				title: 'Planifier chaque semaine en vue Jour ou Semaine',
				body: 'Repérez les semaines chargées avant les examens sans changer d’application.',
			},
		],
		guarantees: [
			{
				value: '100\u00a0%',
				title: 'Hors ligne en amphithéâtre',
				body: 'Lisez vos PDF, cherchez dans vos notes et vérifiez vos échéances même sans Wi-Fi.',
			},
			{
				value: '0\u00a0$',
				title: 'Gratuit à chaque trimestre',
				body: 'Disponible sur macOS, Windows et Linux sans abonnement.',
			},
		],
		faqs: [
			{
				question: 'Puis-je archiver une session après les examens finaux\u00a0?',
				answer:
					'Oui. Votre session est un dossier ordinaire de fichiers Markdown et PDF à garder sur n’importe quel disque ou dépôt Git.',
			},
			{
				question: 'L’IA peut-elle extraire les remises d’un plan de cours\u00a0?',
				answer:
					'Oui. Demandez au Chat d’extraire les dates d’une note de cours vers Tâches. Activez le mode Ask quand vous voulez confirmer chaque ajout.',
			},
			{
				question: 'La recherche locale lit-elle l’intérieur des notes Markdown\u00a0?',
				answer:
					'Oui. La recherche locale couvre noms de fichiers, contenu des notes, tâches et projets entièrement hors ligne.',
			},
		],
		related: ['students', 'voice-workflows', 'solo'],
	},
	linux: {
		slug: 'linux',
		name: 'Utilisateurs Linux',
		shortSummary:
			'Notes Markdown, tâches, calendrier et Orbs libres écrits en Rust.',
		title: 'Notes, tâches, calendrier et agents libres pour Linux · Noura',
		description:
			'Lancez un espace natif en Rust sur Linux avec dossiers Markdown, Tâches, Calendrier, Chat et Orbs gratuits sous licence MIT et synchro chiffrée entre Linux, macOS et Windows.',
		category: 'Profils',
		heading: ['Né sur Linux.', 'Libre sous licence MIT et fichiers locaux.'],
		intro:
			'Linux regorge d’excellents éditeurs de texte, mais manquait d’un logiciel de bureau sous licence MIT réunissant dossiers Markdown, Tâches et Calendrier natifs, agents locaux et synchro chiffrée multiplateforme. Noura comble ce manque en Rust natif.',
		setupNote: 'Configuration Linux type',
		plugins: ['Tâches', 'Projets', 'Calendrier', 'Chat', 'Orbs'],
		syncSummary:
			'Synchro chiffrée Gratuite (100\u00a0Mo, appareils illimités) ou serveur MIT auto-hébergé',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Interface native Calendrier et Tâches de Noura appuyée sur des fichiers Markdown locaux',
		},
		workflowsHeading: [
			'Pensé à la manière Linux\u00a0:',
			'binaire natif et fichiers clairs.',
		],
		workflowsIntro:
			'Performance légère en Rust natif combinée à des répertoires ouverts qui restent compatibles avec Neovim, Helix, VS Code et Git.',
		workflows: [
			{
				title: 'Tâches, Calendrier et Orbs gratuits sur Linux',
				body: 'Activez Tâches, Projets, Calendrier, Chat et Orbs directement dans n’importe quel dossier au lieu de recoller des scripts et logiciels séparés.',
			},
			{
				title: 'Binaire Rust rapide à faible empreinte mémoire',
				body: 'Compilé nativement en Rust pour garder le changement de dossier, les filtres et la recherche immédiats avec bien moins de RAM que les apps web emballées.',
			},
			{
				title: 'Synchronisation entre Linux, macOS et Windows',
				body: 'Gardez station fixe Linux et portable alignés avec la synchro Gratuite chiffrée de bout en bout, ou auto-hébergez le serveur MIT sur votre machine Linux.',
			},
			{
				title: 'Dossiers Markdown ouverts à tout éditeur',
				body: 'Éditez vos notes dans Neovim, Helix ou VS Code et versionnez avec Git. Supprimez le cache de recherche local en tout temps\u00a0: Noura le reconstruit depuis le disque.',
			},
		],
		stepsHeading: ['Démarrer sur Linux', 'en deux minutes.'],
		steps: [
			{
				title: 'Ouvrir un dossier Markdown',
				body: 'Téléchargez la version Linux native ou compilez depuis les sources MIT et pointez Noura vers votre répertoire.',
			},
			{
				title: 'Activer les extensions utiles',
				body: 'Allumez Tâches, Calendrier, Projets, Chat ou Orbs dossier par dossier tout en laissant vos dossiers simples intacts.',
			},
			{
				title: 'Choisir Gratuit chiffré ou auto-hébergé',
				body: 'Synchronisez des appareils illimités gratuitement (100\u00a0Mo), passez à Standard (4\u00a0$\u00a0US/mois annuel) ou lancez le serveur MIT chez vous.',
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
				title: 'Vitesse native sur fichiers locaux',
				body: 'Fonctionne hors ligne sur votre système de fichiers avec faible empreinte mémoire et recherche rapide.',
			},
		],
		faqs: [
			{
				question: 'Pourquoi Linux occupe-t-il une si grande place dans Noura\u00a0?',
				answer:
					'Noura est né sur Linux parce qu’il y manquait une application libre sous licence MIT combinant dossiers Markdown, tâches, calendrier natif, agents locaux et synchronisation multi-appareils.',
			},
			{
				question:
					'Puis-je auto-héberger la synchronisation sur mon serveur Linux\u00a0?',
				answer:
					'Oui. Le serveur de synchronisation sous licence MIT tourne sur votre propre matériel Linux et ne conserve que des données chiffrées de bout en bout.',
			},
			{
				question: 'Puis-je modifier les mêmes fichiers dans Neovim ou Vim\u00a0?',
				answer:
					'Oui. Noura surveille les modifications externes, laisse les notes inchangées identiques octet pour octet et suit les déplacements par identifiants stables.',
			},
		],
		related: ['developers', 'privacy', 'local-ai'],
	},
};

const es: Record<SolutionSlug, SolutionDetailData> = {
	'small-business': {
		slug: 'small-business',
		name: 'Pequeñas empresas y equipos',
		shortSummary:
			'Cerebro de empresa en Markdown abierto, Orbs y sincronización hasta para 20.',
		title: 'Cerebro compartido y espacio abierto para pequeños equipos · Noura',
		description:
			'Dirige tu empresa desde un espacio Markdown abierto que pertenece a tu equipo y a tus agentes de IA. Tableros, tareas, calendario, Orbs y sincronización cifrada hasta para 20 miembros desde $4 USD/mes anual.',
		category: 'Perfiles',
		heading: ['Un cerebro compartido', 'de tu equipo y tus agentes.'],
		intro:
			'Las apps cerradas en la nube reparten documentos de clientes, tableros, transcripciones y memoria de agentes detrás de cuotas por asiento y bases propietarias. Noura mantiene toda tu empresa en una sola carpeta Markdown sincronizada de extremo a extremo hasta para 20 miembros desde $4 USD al mes en facturación anual, o autoalojada gratis bajo licencia MIT.',
		setupNote: 'Espacio típico de empresa',
		plugins: ['Proyectos', 'Tareas', 'Calendario', 'Chat', 'Orbs', 'Transcripción'],
		syncSummary:
			'Estándar ($4 USD/mes anual, 1 GB, 20 miembros) o Plus ($8 USD/mes anual, 10 espacios, hasta 100 GB)',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tareas de un proyecto de equipo agrupadas por fecha límite en Noura',
		},
		workflowsHeading: [
			'Sustituye silos cerrados',
			'por una carpeta abierta.',
		],
		workflowsIntro:
			'Mantén documentos de empresa, tareas, agendas, transcripciones y rutinas autónomas operando sobre los mismos archivos Markdown.',
		workflows: [
			{
				title: 'Transcripciones de llamadas convertidas en tareas',
				body: 'Graba llamadas en tu equipo, guarda transcripciones limpias en Markdown junto a los documentos de clientes y deja que Chat o un Orb convierta las preguntas abiertas en tareas asignadas.',
			},
			{
				title: 'Orbs programados sin recargo por créditos',
				body: 'Ejecuta Orbs en días laborables para señalar entregas atrasadas, preparar resúmenes matutinos y actualizar documentos con tus claves API aprobadas u Ollama.',
			},
			{
				title: 'Pensado para crecer con plugins modulares',
				body: 'Empieza con Tareas, Proyectos, Calendario, Voz, Chat y Orbs. Pídele al Chat crear plugins internos sin conexión, sobre una base diseñada para incorporar futuros plugins de comunicación en equipo en la misma carpeta.',
			},
			{
				title: 'Sincronización de conocimiento cero o autoalojamiento MIT',
				body: 'Cada dispositivo cifra los archivos antes de subirlos para que los servidores nunca lean documentos de clientes. Un solo plan titular Estándar ($4 USD/mes anual) o Plus ($8 USD/mes anual) cubre hasta 20 miembros, o autoaloja gratis.',
			},
		],
		stepsHeading: ['Monta un espacio de equipo', 'en una sola tarde.'],
		steps: [
			{
				title: 'Crea espacios de empresa o clientes',
				body: 'Usa un espacio compartido en Estándar o separa hasta 10 espacios de clientes en Plus, cada uno con sus propios plugins y miembros.',
			},
			{
				title: 'Conecta tu proveedor de IA y tus Orbs',
				body: 'Guarda las claves API aprobadas en el llavero del sistema y define Orbs en Markdown para reportes diarios y seguimientos de llamadas.',
			},
			{
				title: 'Invita hasta a 20 compañeros',
				body: 'Comparte sincronización cifrada donde las personas invitadas entran gratis, o ejecuta el servidor MIT en infraestructura propia.',
			},
		],
		guarantees: [
			{
				value: '$4',
				title: 'USD/mes (anual) hasta para 20 miembros',
				body: 'Estándar da 1 espacio, 1 GB y hasta 20 miembros por $4 USD/mes anual ($5 mensual). Quienes se unen por invitación entran gratis y usan el almacenamiento del titular.',
			},
			{
				value: '100%',
				title: 'Archivo de empresa en Markdown portable',
				body: 'Cada documento, tarea, tablero, transcripción y archivo de memoria de agente queda en Markdown plano en tus equipos, listo para respaldar o mover.',
			},
		],
		faqs: [
			{
				question: '¿Podemos separar espacios por cliente o departamento?',
				answer:
					'Sí. Plus ($8 USD/mes anual) incluye 10 espacios sincronizados con 10 GB y una ampliación opcional de 100 GB ($16 USD/mes anual). Los espacios locales no tienen límite.',
			},
			{
				question: '¿Las personas invitadas tienen que pagar una licencia por asiento?',
				answer:
					'No. Unirse al espacio de otra persona es gratis en los tres planes y cuenta en el almacenamiento del titular. Un titular en Estándar o Plus puede invitar hasta a 20 miembros.',
			},
			{
				question: '¿Podemos autoalojar la sincronización en nuestros propios servidores?',
				answer:
					'Sí. El servidor de sincronización bajo licencia MIT corre en tu propia infraestructura por $0 de licencia y almacena solo datos cifrados.',
			},
		],
		related: ['ai-agents', 'team-projects', 'privacy'],
	},
	'ai-agents': {
		slug: 'ai-agents',
		name: 'Agentes de IA autónomos',
		shortSummary:
			'Programa Orbs aislados en tu espacio Markdown sin recargo por créditos.',
		title: 'Agentes de IA autónomos (Orbs) en Markdown local · Noura',
		description:
			'Delega resúmenes matutinos, creación de tareas, vigilancia de carpetas y llamadas externas por Code Mode MCP a Orbs aislados sobre tu carpeta Markdown sin créditos medidos.',
		category: 'Flujos de trabajo',
		heading: ['Delega trabajo recurrente', 'a agentes de IA aislados.'],
		intro:
			'Entrega resúmenes diarios, organización de tareas, seguimientos de llamadas y vigilancia de carpetas a Orbs definidos como archivos Markdown planos. Corren directo sobre tu espacio local en un entorno aislado del sistema, llaman herramientas externas bajo demanda por Code Mode MCP, esperan aprobaciones firmadas por tu dispositivo y no cobran créditos medidos.',
		setupNote: 'Flujo de agentes autónomos',
		plugins: ['Orbs', 'Chat', 'Tareas', 'Proyectos', 'Calendario'],
		syncSummary:
			'Gratis en local con tus propias claves API u Ollama; sincroniza con cualquier plan',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'Espacio de Noura mostrando un agente de IA creando tareas y actualizando notas de proyecto',
		},
		workflowsHeading: ['Rutinas proactivas,', 'verificables en cada paso.'],
		workflowsIntro:
			'Guarda instrucciones de agentes, horarios y memoria persistente en archivos Markdown normales junto al trabajo que atienden.',
		workflows: [
			{
				title: 'Resúmenes matutinos y vigilancia de carpetas',
				body: 'Programa Orbs para revisar tareas y agenda a las 08:00, o actívalos cuando llegue una nueva transcripción a una carpeta. Crean tareas, actualizan documentos de proyecto y guardan memoria persistente en Markdown.',
			},
			{
				title: 'Herramientas externas bajo demanda por Code Mode MCP',
				body: 'Conecta Orbs y Chat con tus herramientas externas mediante Code Mode MCP saliente. Los agentes descubren y llaman una herramienta solo cuando el paso la necesita en lugar de llenar cada solicitud con esquemas gigantes.',
			},
			{
				title: 'Entorno aislado del sistema y aprobaciones firmadas',
				body: 'Cada comando corre en un entorno aislado del sistema con rastreo de riesgo. Antes de borrar archivos, escribir fuera de alcance o contactar un sitio nuevo, el Orb pausa para pedir tu aprobación firmada desde escritorio o móvil.',
			},
			{
				title: 'Tus modelos, sin recargo por créditos',
				body: 'Usa claves API para más de 300 proveedores guardadas en el llavero del sistema, inicia sesión con ChatGPT Plus o Pro o corre Ollama sin conexión. Noura no añade margen por acción ni vende paquetes de créditos.',
			},
		],
		stepsHeading: ['Pon tu primer Orb', 'a trabajar en minutos.'],
		steps: [
			{
				title: 'Define un Orb en Markdown plano',
				body: 'Escribe el objetivo de la rutina, su horario o carpeta vigilada y las herramientas permitidas dentro de un archivo Markdown en tu espacio.',
			},
			{
				title: 'Conecta tu modelo y tus herramientas externas',
				body: 'Añade una clave API en el llavero del sistema o elige Ollama local, y adjunta las herramientas de Code Mode MCP que necesite la rutina.',
			},
			{
				title: 'Revisa ejecuciones y aprueba pasos delicados',
				body: 'Deja que los Orbs preparen resúmenes y actualicen listas de rutina automáticamente mientras confirmas acciones destructivas o externas desde tu equipo o teléfono.',
			},
		],
		guarantees: [
			{
				value: '$0',
				title: 'Recargo por créditos de IA en Noura',
				body: 'Usa Chat y Orbs con tus propias claves API, ChatGPT Plus o Pro u Ollama local sin cargos por acción.',
			},
			{
				value: 'Local',
				title: 'Entorno aislado y permisos firmados',
				body: 'Los comandos se ejecutan en un entorno aislado en tu máquina, los secretos quedan en el llavero del sistema y cada paso riesgoso espera tu aprobación firmada.',
			},
		],
		faqs: [
			{
				question: '¿En qué se diferencian los Orbs del Chat interactivo?',
				answer:
					'El Chat es tu entorno interactivo para preguntas en directo, ediciones, trabajo en terminal y compilación sin conexión de nuevos plugins propios. Los Orbs son agentes autónomos de larga duración definidos en Markdown que se activan por horario o cambios de archivos, guardan memoria persistente en Markdown y esperan aprobaciones firmadas.',
			},
			{
				question: '¿Cómo mantiene seguros Noura los comandos autónomos?',
				answer:
					'Cada Orb solo puede llamar las herramientas listadas en su archivo y corre comandos dentro de un entorno aislado del sistema con protección frente a datos no confiables. Borrar archivos, salir de su alcance o conectar un sitio nuevo requiere tu aprobación explícita en escritorio o móvil.',
			},
			{
				question: '¿Puedo correr Orbs sin conexión y sin pagar tokens en la nube?',
				answer:
					'Sí. Apunta Noura a Ollama en tu equipo para que tus Orbs lean tu carpeta Markdown y completen sus rutinas en local sin tráfico en la nube.',
			},
		],
		related: ['small-business', 'local-ai', 'developers'],
	},
	'team-projects': {
		slug: 'team-projects',
		name: 'Proyectos y tableros en equipo',
		shortSummary:
			'Conecta minutas, tableros de tareas, Orbs y sincronización cifrada.',
		title: 'Proyectos compartidos y tableros en Markdown · Noura',
		description:
			'Mantén documentos de clientes, tableros de proyecto, fechas límite, Orbs de seguimiento y sincronización cifrada de extremo a extremo en una carpeta Markdown abierta hasta para 20 miembros.',
		category: 'Flujos de trabajo',
		heading: ['Del documento inicial', 'al proyecto entregado.'],
		intro:
			'Cuando las especificaciones viven en una app y los tableros en otra, el contexto se duplica y se desactualiza. Mantén documentos, tareas, tableros y Orbs matutinos en la misma carpeta Markdown cifrada.',
		setupNote: 'Configuración para proyectos en equipo',
		plugins: ['Proyectos', 'Tareas', 'Calendario', 'Chat', 'Orbs'],
		syncSummary:
			'Estándar ($4 USD/mes anual) o Plus ($8 USD/mes anual), hasta 20 miembros',
		visual: {
			kind: 'screen',
			file: 'tasks',
			alt: 'Tareas de equipo agrupadas por fecha límite con el panel de detalles abierto',
		},
		workflowsHeading: ['Una carpeta abierta', 'para planificar y entregar.'],
		workflowsIntro:
			'Dale a cada integrante y a cada agente los mismos archivos, tableros y fechas límite sin duplicar contexto.',
		workflows: [
			{
				title: 'Documentos iniciales ligados directo a tareas',
				body: 'Convierte preguntas abiertas de un brief en entregables con fecha límite, manualmente o pidiendo al Chat que los pase a Tareas.',
			},
			{
				title: 'Listas por vencimiento y tableros sobre una sola fuente',
				body: 'Alterna entre listas agrupadas por fecha, vistas de calendario y tableros de proyecto respaldados por los mismos archivos Markdown.',
			},
			{
				title: 'Resúmenes matutinos automatizados',
				body: 'Programa un Orb en días laborables para mostrar entregables atrasados, resumir cambios del día anterior y preparar el estado diario.',
			},
			{
				title: 'Sincronización cifrada hasta para 20 miembros',
				body: 'Colabora de extremo a extremo en macOS, Windows y Linux bajo un solo plan titular donde los compañeros invitados entran gratis.',
			},
		],
		stepsHeading: ['Lanza un tablero compartido', 'en minutos.'],
		steps: [
			{
				title: 'Activa Proyectos, Tareas y Calendario',
				body: 'Enciende los plugins integrados una sola vez en el espacio compartido para que todo el equipo tenga las mismas vistas y herramientas de IA.',
			},
			{
				title: 'Redacta el brief y enlaza entregables',
				body: 'Escribe el documento de arranque en Markdown, vincula tareas con vencimiento y añade un Orb de seguimiento semanal si lo necesitas.',
			},
			{
				title: 'Activa la sincronización cifrada',
				body: 'Invita hasta a 20 compañeros en Estándar o Plus, o ejecuta el servidor MIT internamente.',
			},
		],
		guarantees: [
			{
				value: '20',
				title: 'Miembros por espacio sincronizado',
				body: 'Incluido en Estándar ($4 USD/mes anual) y Plus ($8 USD/mes anual), con acceso gratuito para personas invitadas.',
			},
			{
				value: '10',
				title: 'Espacios sincronizados en Plus',
				body: 'Separa clientes o departamentos con 10 GB (o 100 GB) de almacenamiento cifrado de extremo a extremo.',
			},
		],
		faqs: [
			{
				question: '¿Todo el equipo necesita el mismo sistema operativo?',
				answer:
					'No. Pueden combinar macOS, Windows y Linux dentro del mismo espacio sincronizado.',
			},
			{
				question: '¿Qué ocurre si dos personas editan un archivo al mismo tiempo?',
				answer:
					'Noura rastrea las revisiones de archivo y muestra los cambios que se solapan para revisarlos en lugar de sobrescribir en silencio.',
			},
			{
				question: '¿Podemos autoalojar la sincronización en vez de contratar un plan alojado?',
				answer:
					'Sí. Despliega el servidor de sincronización bajo licencia MIT en tu propia máquina o nube por $0 de licencia.',
			},
		],
		related: ['small-business', 'ai-agents', 'privacy'],
	},
	'local-ai': {
		slug: 'local-ai',
		name: 'IA local y MCP',
		shortSummary:
			'Ollama, claves en tu llavero, Chat, Orbs y MCP bidireccional.',
		title: 'IA local con Ollama, Chat, Orbs y MCP bidireccional · Noura',
		description:
			'Corre Ollama en tu equipo, guarda claves API en el llavero del sistema, delega en Orbs aislados, compila plugins sin conexión desde el Chat y conecta herramientas por MCP bidireccional.',
		category: 'Flujos de trabajo',
		heading: ['IA bajo tus reglas.', 'Tus claves quedan en tu llavero.'],
		intro:
			'Usa Ollama sin conexión en tu propio hardware, trae claves API para más de 300 proveedores o inicia sesión con ChatGPT Plus o Pro. Guarda tus secretos en el llavero del sistema, llama herramientas externas por Code Mode MCP y abre tu carpeta Markdown a agentes de código de confianza mediante el servidor MCP integrado.',
		setupNote: 'Configuración de IA y MCP',
		plugins: ['Chat', 'Orbs', 'Tareas', 'Proyectos'],
		syncSummary:
			'Funciona totalmente sin conexión con Ollama, o con cualquier plan de sincronización',
		visual: {
			kind: 'screen',
			file: 'ai',
			alt: 'Chat de IA en Noura leyendo tareas y escribiendo actualizaciones en el espacio',
		},
		workflowsHeading: ['Límites claros', 'para cada llamada de IA.'],
		workflowsIntro:
			'Cada modelo, herramienta y regla de aprobación deja explícito qué se queda en tu dispositivo y qué sale a tu proveedor.',
		workflows: [
			{
				title: 'Totalmente local con Ollama',
				body: 'Apunta Chat y Orbs a Ollama en tu equipo para que notas, tareas y consultas permanezcan sin conexión en tu propio hardware.',
			},
			{
				title: 'Más de 300 proveedores y ChatGPT Plus o Pro',
				body: 'Conecta claves de OpenAI, Anthropic, Google Gemini, Mistral, DeepSeek, xAI y cientos más, o inicia sesión con ChatGPT. La búsqueda web cita fuentes sin clave extra y Noura cobra cero margen.',
			},
			{
				title: 'Chat interactivo y creación de plugins sin conexión',
				body: 'Usa el Chat sobre tu carpeta para editar archivos, correr comandos aislados o describir un flujo faltante y compilar un plugin aislado sin conexión ni configuración de desarrollo.',
			},
			{
				title: 'MCP bidireccional para herramientas abiertas',
				body: 'Code Mode MCP saliente deja que Chat y Orbs llamen herramientas externas bajo demanda sin inflar las solicitudes. El servidor MCP entrante abre tu carpeta de Noura a agentes de código de confianza.',
			},
		],
		stepsHeading: ['Conecta IA', 'sin ceder tus claves.'],
		steps: [
			{
				title: 'Elige Ollama o añade una clave API',
				body: 'Las claves viven en el Llavero de macOS, el Administrador de credenciales de Windows o el almacén de secretos de Linux, nunca en tus archivos del espacio.',
			},
			{
				title: 'Elige tu modo de aprobación',
				body: 'Activa Ask en el Chat para confirmar cada cambio mientras pruebas, o mantén Auto y aprueba acciones destructivas, fuera de alcance o externas nuevas. Los Orbs esperan aprobaciones firmadas.',
			},
			{
				title: 'Conecta MCP saliente o entrante',
				body: 'Añade servidores Code Mode MCP para Chat y Orbs, o copia la configuración MCP entrante para conectar agentes de código de confianza a tu carpeta.',
			},
		],
		guarantees: [
			{
				value: 'OS',
				title: 'Llavero de credenciales del sistema',
				body: 'Las claves API nunca se escriben en archivos del espacio, cachés locales, registros ni instantáneas de sincronización.',
			},
			{
				value: '300+',
				title: 'Proveedores, Ollama y ChatGPT',
				body: 'Cambia de modelo o pasa a modo sin conexión cuando quieras sin tocar una sola nota Markdown.',
			},
		],
		faqs: [
			{
				question: '¿Noura ve mis claves API o revende créditos de IA?',
				answer:
					'No. Las claves permanecen en el gestor de credenciales del sistema, las solicitudes van directo al proveedor elegido o a Ollama y Noura cobra cero recargo por tokens.',
			},
			{
				question: '¿El historial de Chat y la memoria de Orbs se guardan en mi carpeta?',
				answer:
					'Sí. Tanto las conversaciones del Chat como la memoria persistente de los Orbs se guardan como archivos Markdown legibles dentro de tu carpeta.',
			},
			{
				question: '¿Los clientes MCP entrantes piden confirmación en cada edición?',
				answer:
					'No. El servidor MCP entrante corre sin avisos por llamada, así que conecta solo agentes y herramientas de confianza.',
			},
		],
		related: ['ai-agents', 'developers', 'privacy'],
	},
	developers: {
		slug: 'developers',
		name: 'Desarrolladores y creadores con IA',
		shortSummary:
			'Markdown para Git, MCP bidireccional y plugins WebAssembly aislados.',
		title: 'Espacio Markdown abierto, MCP bidireccional y plugins Wasm · Noura',
		description:
			'Trabaja con carpetas Markdown compatibles con Git, MCP bidireccional (Code Mode saliente y servidor entrante), plugins WebAssembly en Rust o TypeScript y servidor de sincronización MIT.',
		category: 'Perfiles',
		heading: ['Archivos listos para Git.', 'MCP bidireccional y Wasm integrados.'],
		intro:
			'Edita especificaciones y tareas en Neovim, VS Code o scripts mientras Noura vigila los cambios en disco. Conecta agentes de código externos por el servidor MCP integrado, da a Chat y Orbs acceso por Code Mode MCP y crea plugins WebAssembly en Rust, TypeScript o directo desde el Chat.',
		setupNote: 'Espacio típico de desarrollo',
		plugins: ['Chat', 'Orbs', 'Tareas', 'Proyectos', 'Plugins propios'],
		syncSummary:
			'Git, sincronización Plus o servidor MIT autoalojado en tu infraestructura',
		visual: { kind: 'part', name: 'mcp' },
		workflowsHeading: ['Archivos abiertos, núcleo compartido,', 'extensiones aisladas.'],
		workflowsIntro:
			'La aplicación de escritorio, los plugins WebAssembly y el servidor MCP integrado llaman a los mismos servicios en Rust sobre tu carpeta local.',
		workflows: [
			{
				title: 'Editores externos y diffs limpios en Git',
				body: 'Especificaciones, notas, tareas y archivos de agentes quedan en Markdown plano en disco. Edita desde cualquier terminal o IDE mientras Noura recarga cambios y marca conflictos.',
			},
			{
				title: 'Servidor MCP entrante y Code Mode MCP saliente',
				body: 'Expone tu espacio a agentes de código externos con el servidor MCP integrado (`noura mcp`) y deja que Chat y Orbs llamen herramientas MCP externas bajo demanda sin llenar el contexto.',
			},
			{
				title: 'Plugins WebAssembly en Rust o TypeScript',
				body: 'Crea vistas nativas y herramientas de agentes aisladas con el SDK de Rust o el kit de TypeScript bajo permisos aprobados, o pídele al Chat que compile y prepare un plugin sin conexión.',
			},
			{
				title: 'App y servidor de sincronización bajo licencia MIT',
				body: 'Revisa el cliente de escritorio, el entorno de plugins y el servidor de sincronización cifrada en GitHub, compila desde las fuentes o autoaloja en tu propia máquina.',
			},
		],
		stepsHeading: ['Extiende y automatiza', 'en minutos.'],
		steps: [
			{
				title: 'Apunta Noura a un repositorio o proyecto',
				body: 'Guarda notas de arquitectura, registros de decisiones y listas de tareas versionadas junto al código fuente.',
			},
			{
				title: 'Conecta MCP en ambos sentidos',
				body: 'Copia la configuración MCP entrante para tus agentes de código de confianza y añade servidores Code Mode MCP para Chat y Orbs.',
			},
			{
				title: 'Publica un plugin WebAssembly',
				body: 'Desarrolla en Rust o TypeScript con los SDK oficiales, o describe la herramienta en el Chat para compilarla sin conexión.',
			},
		],
		guarantees: [
			{
				value: 'MIT',
				title: 'App, SDK y servidor de código abierto',
				body: 'La aplicación de escritorio, el lector de formato de archivos, los SDK de plugins y el servidor de sincronización cifrada tienen licencia MIT.',
			},
			{
				value: 'Wasm',
				title: 'Límite de permisos aislado',
				body: 'Cada plugin integrado o de terceros corre dentro de un entorno WebAssembly con permisos aprobados y nunca recibe credenciales del sistema.',
			},
		],
		faqs: [
			{
				question: '¿Puedo mantener un espacio de Noura dentro de un repositorio Git?',
				answer:
					'Sí. Notas, tareas, proyectos, archivos de Orbs y configuración del espacio son archivos de texto hechos para diffs limpios y control de versiones.',
			},
			{
				question: '¿Cómo funcionan los permisos y pruebas de plugins propios?',
				answer:
					'Cada plugin declara las capacidades que necesita y corre dentro de un entorno WebAssembly. Los SDK de TypeScript y Rust incluyen entornos de prueba locales sobre los mismos servicios que la app de escritorio.',
			},
			{
				question: '¿Puedo compilar Noura desde el código fuente?',
				answer:
					'Sí. Instala la versión de Rust fijada en el repositorio, compila los plugins WebAssembly incluidos y ejecuta la aplicación de escritorio desde las fuentes.',
			},
		],
		related: ['ai-agents', 'local-ai', 'linux'],
	},
	solo: {
		slug: 'solo',
		name: 'Independientes e investigación',
		shortSummary:
			'Segundo cerebro Markdown duradero con voz local y Orbs personales.',
		title: 'Segundo cerebro abierto para independientes e investigación · Noura',
		description:
			'Construye un archivo duradero de investigación con PDF, notas Markdown planas, dictado local sin conexión y Orbs personales sin ataduras de proveedor.',
		category: 'Perfiles',
		heading: ['Un segundo cerebro personal', 'legible dentro de diez años.'],
		intro:
			'Guarda artículos, borradores largos, agendas diarias y rutinas personales en una carpeta Markdown que respaldas con Time Machine, rsync o Git. Dicta sin conexión y deja que tus Orbs personales atiendan resúmenes matutinos y triage sobre tus archivos.',
		setupNote: 'Espacio típico individual',
		plugins: ['Tareas', 'Calendario', 'Dictado', 'Chat', 'Orbs'],
		syncSummary:
			'Sin conexión (sin cuenta) o sincronización cifrada Gratis / Estándar entre tus equipos',
		visual: { kind: 'part', name: 'calendar-day' },
		workflowsHeading: ['Espacio tranquilo para escribir,', 'listo para agentes propios.'],
		workflowsIntro:
			'Mantén ocultos los tableros de equipo cuando trabajas por tu cuenta para enfocar tu carpeta en lectura, escritura y agenda diaria.',
		workflows: [
			{
				title: 'PDF de referencia junto a notas de síntesis',
				body: 'Abre PDF de investigación e imágenes en pestañas al lado de tus borradores Markdown dentro de la misma carpeta.',
			},
			{
				title: 'Dictado local sin manos',
				body: 'Descarga modelos de voz en tu equipo para dictar ideas en Noura o pegar el texto reconocido en tus otras apps de escritura.',
			},
			{
				title: 'Orbs personales para resúmenes y triage',
				body: 'Programa un Orb matutino para revisar tareas abiertas y notas de lectura, o mantén la IA 100 % local con Ollama en tu máquina.',
			},
			{
				title: 'Búsqueda local rápida que nunca encierra tus datos',
				body: 'Encuentra citas entre cientos de artículos y notas en milisegundos. Borra la caché local de búsqueda cuando quieras y Noura la reconstruye desde tus archivos Markdown.',
			},
		],
		stepsHeading: ['Empieza con tu', 'carpeta de notas actual.'],
		steps: [
			{
				title: 'Abre tu carpeta de archivo',
				body: 'Apunta Noura a un directorio existente de notas Markdown y PDF sin migrar a una bóveda propietaria.',
			},
			{
				title: 'Deja activos solo los plugins que usas',
				body: 'Enciende Dictado, Tareas, Calendario, Chat u Orbs y deja apagadas las herramientas que no necesites.',
			},
			{
				title: 'Respalda o sincroniza a tu manera',
				body: 'Sigue usando Time Machine, rsync o Git en local, o activa sincronización cifrada Gratis o Estándar entre tus equipos.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Cuentas obligatorias en local',
				body: 'Instala Noura y trabaja sin conexión de forma indefinida sin crear una cuenta.',
			},
			{
				value: '100%',
				title: 'Archivos Markdown portables',
				body: 'Cada nota, tarea y archivo de memoria de agente sigue siendo Markdown estándar legible en cualquier editor.',
			},
		],
		faqs: [
			{
				question: '¿Puedo abrir una carpeta existente de archivos Markdown?',
				answer:
					'Sí. Abre tu carpeta actual directamente como espacio de Noura sin convertir ni mover tus archivos.',
			},
			{
				question: '¿Noura modifica notas que solo abro para leer?',
				answer:
					'No. Abrir, leer y cerrar una nota sin cambios la deja idéntica byte a byte en el disco.',
			},
			{
				question: '¿Puedo usar IA y dictado sin tráfico en la nube?',
				answer:
					'Sí. Combina modelos locales de Ollama en los ajustes de IA con modelos de voz descargados en tu equipo.',
			},
		],
		related: ['ai-agents', 'local-ai', 'voice-workflows'],
	},
	'voice-workflows': {
		slug: 'voice-workflows',
		name: 'Voz y notas de reunión',
		shortSummary:
			'Dicta sin conexión, transcribe llamadas en local y activa Orbs al terminar.',
		title: 'Dictado sin conexión y transcripción local de reuniones · Noura',
		description:
			'Dicta notas localmente, captura micrófono y audio del sistema en tu equipo sin bots en llamadas y activa Orbs para convertir transcripciones Markdown en tareas asignadas.',
		category: 'Flujos de trabajo',
		heading: ['Captura voz en local.', 'Convierte llamadas en tareas.'],
		intro:
			'Evita bots externos entrando a tus llamadas. Captura micrófono y audio del sistema con modelos de voz a texto en tu equipo, dicta en cualquier aplicación y deja que un Orb convierta las transcripciones Markdown en decisiones y tareas.',
		setupNote: 'Configuración de voz y agentes',
		plugins: ['Dictado', 'Transcripción', 'Orbs', 'Tareas'],
		syncSummary:
			'Los modelos quedan en tu equipo; las transcripciones Markdown se sincronizan si quieres',
		visual: { kind: 'part', name: 'plugins' },
		workflowsHeading: ['De la voz', 'a tareas Markdown asignadas.'],
		workflowsIntro:
			'La captura de audio y el reconocimiento de voz corren directo en tu computadora para mantener tus grabaciones bajo tu control.',
		workflows: [
			{
				title: 'Dicta en Noura o en otras apps de escritorio',
				body: 'Dicta borradores rápidos en notas Markdown o pega el texto reconocido directo en correo y mensajería.',
			},
			{
				title: 'Captura micrófono y audio del sistema',
				body: 'Transcribe ambos lados de llamadas con clientes, entrevistas y clases con modelos locales sin bots externos.',
			},
			{
				title: 'Seguimientos automáticos con Orb tras la reunión',
				body: 'Activa un Orb en cuanto termina la transcripción para resumir acuerdos, actualizar notas del proyecto y registrar tareas en Markdown.',
			},
			{
				title: 'Almacenamiento local de modelos',
				body: 'Los modelos descargados y las opciones de micrófono permanecen en los datos locales de tu equipo, aparte de las carpetas sincronizadas.',
			},
		],
		stepsHeading: ['Empieza a transcribir', 'sin bots de audio en la nube.'],
		steps: [
			{
				title: 'Activa Dictado y Transcripción',
				body: 'Enciende ambos plugins de voz en Settings > Plugins en los espacios que los necesiten.',
			},
			{
				title: 'Descarga un modelo local de voz',
				body: 'Elige un modelo del catálogo integrado directamente en tu máquina.',
			},
			{
				title: 'Conecta un Orb tras la reunión',
				body: 'Configura un Orb para vigilar transcripciones terminadas y pasar los acuerdos directo a Tareas.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Bots uniéndose a tus llamadas',
				body: 'El audio se captura localmente mediante micrófono y audio del sistema sin participantes externos.',
			},
			{
				value: 'Local',
				title: 'Motor de voz en tu equipo',
				body: 'El reconocimiento corre sin conexión en tu computadora y guarda transcripciones Markdown planas.',
			},
		],
		faqs: [
			{
				question: '¿Los modelos de voz cuentan en mi espacio de sincronización?',
				answer:
					'No. Los modelos y preferencias de audio del dispositivo viven en tu carpeta local de datos de la app, aparte de la sincronización.',
			},
			{
				question: '¿Un Orb puede resumir transcripciones totalmente sin conexión?',
				answer:
					'Sí. Combina Transcripción con modelos locales de Ollama para que ni el audio ni el texto salgan de tu computadora.',
			},
			{
				question: '¿El dictado funciona fuera de Noura?',
				answer:
					'Sí. Noura puede pegar el texto reconocido directamente en otras aplicaciones de tu escritorio.',
			},
		],
		related: ['ai-agents', 'small-business', 'local-ai'],
	},
	privacy: {
		slug: 'privacy',
		name: 'Privacidad y propiedad de archivos',
		shortSummary:
			'Markdown plano en disco, permisos firmados para agentes y sincronización cifrada.',
		title: 'Propiedad en archivos planos, agentes aislados y sincronización cifrada · Noura',
		description:
			'Archivos Markdown planos en tu disco, cero telemetría en la app, métricas sin cookies, agentes en entorno aislado con aprobaciones firmadas y sincronización cifrada MIT.',
		category: 'Propiedad',
		heading: ['Archivos planos primero.', 'Sincronización cifrada opcional.'],
		intro:
			'Todas las funciones locales operan sin conexión y sin nuestros servidores. Tu espacio es una carpeta de archivos Markdown planos en disco, los agentes de IA corren dentro de un entorno aislado con aprobaciones firmadas y la sincronización opcional cifra todo antes de subirlo.',
		setupNote: 'Garantías fundamentales',
		plugins: ['Válido con cualquier combinación de plugins'],
		syncSummary:
			'Sincronización cifrada alojada opcional o servidor MIT autoalojado',
		visual: { kind: 'part', name: 'file-tree' },
		workflowsHeading: ['Diseñado para propiedad', 'permanente de tus archivos.'],
		workflowsIntro:
			'Estas reglas rigen la aplicación de escritorio, los plugins WebAssembly, Chat, Orbs, MCP y la sincronización.',
		workflows: [
			{
				title: 'Archivos Markdown planos en tu disco',
				body: 'Cada nota, tarea, proyecto, transcripción y registro de memoria de agente queda como un archivo Markdown normal que puedes respaldar o editar en cualquier sitio.',
			},
			{
				title: 'Agentes en entorno aislado y claves en el llavero',
				body: 'Los Orbs ejecutan comandos en un entorno aislado del sistema y piden aprobaciones firmadas antes de pasos riesgosos o externos. Las claves API se quedan en el llavero del sistema.',
			},
			{
				title: 'Sincronización cifrada de extremo a extremo',
				body: 'Cada dispositivo cifra los archivos localmente antes de subirlos. Los servidores alojados guardan solo datos cifrados y no pueden leer tu espacio.',
			},
			{
				title: 'Cero telemetría en la app y licencia MIT',
				body: 'La aplicación de escritorio no envía analíticas ni reportes de fallos, y noura.app cuenta visitas sin cookies. Audita el cliente y el servidor de sincronización en GitHub bajo licencia MIT.',
			},
		],
		stepsHeading: ['Comprueba la propiedad', 'en tu propio equipo.'],
		steps: [
			{
				title: 'Inspecciona tu carpeta de trabajo',
				body: 'Abre cualquier nota, tarea, proyecto o archivo de Orb en TextEdit, Bloc de notas o Vim y verás Markdown estándar.',
			},
			{
				title: 'Haz copias externas cuando quieras',
				body: 'Respalda tu carpeta con Time Machine, rsync o Git, y borra la caché local de búsqueda sin perder un solo archivo.',
			},
			{
				title: 'Audita o autoaloja la sincronización',
				body: 'Revisa el cliente y el servidor de sincronización de código abierto en GitHub bajo licencia MIT, o aloja el servicio en tu propio equipo.',
			},
		],
		guarantees: [
			{
				value: '0',
				title: 'Telemetría y analíticas en la app',
				body: 'Cero analíticas y cero reportes de fallos en la aplicación de escritorio. El sitio cuenta visitas sin cookies.',
			},
			{
				value: 'MIT',
				title: 'Licencia de la app y del servidor',
				body: 'Lee, audita, modifica y autoaloja sin ataduras a servidores propietarios.',
			},
		],
		faqs: [
			{
				question: '¿Noura puede leer mi espacio si activo la sincronización alojada?',
				answer:
					'No. Tus dispositivos cifran los archivos antes de subirlos y las claves de descifrado permanecen en tus dispositivos y en los de los miembros invitados.',
			},
			{
				question: '¿Qué pasa si Noura cerrara la sincronización alojada?',
				answer:
					'Cada archivo ya está en tu equipo en Markdown plano, y puedes autoalojar el servidor de sincronización abierto bajo licencia MIT.',
			},
			{
				question: '¿Dónde están publicados los términos legales y la privacidad?',
				answer:
					'Nuestra Política de privacidad, los Términos y la Política de cookies están publicados en inglés, francés y español en el pie de página.',
			},
		],
		related: ['small-business', 'ai-agents', 'developers'],
	},
	students: {
		slug: 'students',
		name: 'Estudiantes',
		shortSummary:
			'Apuntes sin conexión, PDF, fechas de entrega y sincronización para 4.',
		title: 'Espacio sin conexión para estudiantes y trabajos en grupo · Noura',
		description:
			'Organiza apuntes, PDF del temario, fechas de exámenes y trabajos en grupo de hasta 4 personas en carpetas Markdown sin conexión por $0 con sincronización cifrada gratis.',
		category: 'Perfiles',
		heading: ['Cada curso en una carpeta.', 'Gratis hasta graduarte y después.'],
		intro:
			'El Wi-Fi del campus falla y el presupuesto estudiantil suele ser ajustado. Noura corre sin conexión en macOS, Windows y Linux por $0, abre los PDF del temario junto a tus apuntes Markdown y te deja archivos portables que conservas años después.',
		setupNote: 'Espacio típico de estudiante',
		plugins: ['Tareas', 'Calendario', 'Transcripción', 'Chat (opcional)'],
		syncSummary:
			'App gratis + Sincronización gratis (1 espacio, 100 MB, hasta 4 miembros)',
		visual: {
			kind: 'screen',
			file: 'files',
			alt: 'Noura mostrando apuntes de clase junto a carpetas organizadas del semestre',
		},
		workflowsHeading: ['Pensado para clases,', 'laboratorios y trabajos en grupo.'],
		workflowsIntro:
			'Activa Tareas, Calendario y Transcripción dentro del espacio del semestre mientras mantienes limpias tus carpetas personales.',
		workflows: [
			{
				title: 'Apuntes junto a los PDF del curso',
				body: 'Abre diapositivas y lecturas en pestañas junto a tus apuntes Markdown y busca en todas tus materias sin conexión.',
			},
			{
				title: 'Un calendario para exámenes y laboratorios',
				body: 'Anota las entregas del temario como tareas y ve cada fecha límite junto a tus bloques de clase en el calendario mensual o semanal.',
			},
			{
				title: 'Proyectos en grupo de hasta 4 compañeros',
				body: 'Comparte una carpeta cifrada en el plan Gratis (100 MB, 4 miembros) para repartir tareas y redactar informes juntos.',
			},
			{
				title: 'Transcripción en tu equipo e IA local opcional',
				body: 'Usa modelos locales de voz en tu portátil para transcribir repasos de estudio y conecta Ollama si quieres repasar sin subir nada a la nube.',
			},
		],
		stepsHeading: ['Prepara tu semestre', 'en tres minutos.'],
		steps: [
			{
				title: 'Crea una carpeta para el semestre',
				body: 'Añade una subcarpeta por materia para apuntes en Markdown, diapositivas y PDF de lecturas.',
			},
			{
				title: 'Activa Tareas y Calendario',
				body: 'Enciende ambos plugins en Settings > Plugins para ver exámenes en listas y en la cuadrícula del calendario.',
			},
			{
				title: 'Comparte trabajos grupales gratis',
				body: 'Invita hasta a 3 compañeros en el plan Gratis cuando arranque un proyecto en equipo, o trabaja cada curso sin conexión.',
			},
		],
		guarantees: [
			{
				value: '$0',
				title: 'App de escritorio y sincronización para 4',
				body: 'La aplicación de escritorio es gratis siempre bajo MIT. La sincronización Gratis cubre 1 espacio, 100 MB, dispositivos ilimitados y hasta 4 miembros.',
			},
			{
				value: '100%',
				title: 'Markdown plano que conservas',
				body: 'Al graduarte, cada apunte y PDF sigue siendo legible en Finder, Explorador, Git o cualquier editor de texto.',
			},
		],
		faqs: [
			{
				question: '¿Necesito un correo universitario para usar Noura gratis?',
				answer:
					'No. La aplicación de escritorio y el plan Gratis cuestan $0 para todo el mundo sin verificación académica.',
			},
			{
				question: '¿Noura funciona en aulas o viajes sin Wi-Fi?',
				answer:
					'Sí. Notas, tareas, calendarios, búsqueda local, modelos de voz y Ollama funcionan sin conexión en tu portátil.',
			},
			{
				question: '¿Qué pasa si nuestro trabajo grupal necesita más de 100 MB?',
				answer:
					'La sincronización Estándar ($4 USD/mes anual) amplía un espacio a 1 GB y hasta 20 miembros, y los compañeros invitados entran gratis.',
			},
		],
		related: ['course-notes', 'voice-workflows', 'solo'],
	},
	'course-notes': {
		slug: 'course-notes',
		name: 'Apuntes y fechas de entrega',
		shortSummary:
			'Combina apuntes Markdown de clase, PDF y calendario de exámenes.',
		title: 'Apuntes, PDF del temario y fechas de exámenes · Noura',
		description:
			'Mantén conectados apuntes de clase, PDF del programa, lecturas y fechas de exámenes en un espacio Markdown sin conexión que conservas al graduarte.',
		category: 'Flujos de trabajo',
		heading: ['Clases, PDF y exámenes', 'en una carpeta por semestre.'],
		intro:
			'Deja de repartir apuntes entre diapositivas, PDF en el navegador y recordatorios en el teléfono. Abre el temario junto a tus apuntes Markdown y lleva cada entrega en un solo calendario sin conexión.',
		setupNote: 'Configuración para cursos',
		plugins: ['Tareas', 'Calendario', 'Transcripción', 'Chat (opcional)'],
		syncSummary:
			'Sin conexión o sincronización Gratis entre portátil y equipo de laboratorio',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Vista de calendario mostrando fechas de exámenes y entregas de tareas',
		},
		workflowsHeading: ['Del PDF del temario', 'al cierre del semestre.'],
		workflowsIntro:
			'Todo el material de un periodo queda consultable sin conexión en una carpeta Markdown y listo para reusar después.',
		workflows: [
			{
				title: 'PDF del programa en la pestaña de al lado',
				body: 'Mantén listas de lectura y diapositivas abiertas junto a la nota Markdown donde las resumes.',
			},
			{
				title: 'Fechas del temario convertidas en tareas',
				body: 'Registra parciales, entregas de laboratorio y ensayos como tareas con fecha enlazadas a tus apuntes, o pídele al Chat extraerlas.',
			},
			{
				title: 'Búsqueda rápida en todas las materias',
				body: 'Busca un teorema o término en la paleta de comandos para encontrar el apunte de clase y el material de apoyo sin conexión.',
			},
			{
				title: 'Repaso con voz local',
				body: 'Transcribe sesiones de estudio grabadas en tu equipo a Markdown plano para repasar antes del examen.',
			},
		],
		stepsHeading: ['Organiza un semestre', 'en tres pasos.'],
		steps: [
			{
				title: 'Crea una carpeta por materia',
				body: 'Guarda los PDF y apuntes semanales en subcarpetas por curso dentro de tu espacio del semestre.',
			},
			{
				title: 'Anota cada fecha límite una sola vez',
				body: 'Registra entregas en Tareas con fecha límite para que aparezcan automáticamente en el Calendario.',
			},
			{
				title: 'Revisa cada semana en vista Día o Semana',
				body: 'Detecta semanas cargadas antes de los parciales sin cambiar de aplicación.',
			},
		],
		guarantees: [
			{
				value: '100%',
				title: 'Funciona sin conexión en el aula',
				body: 'Abre PDF, busca apuntes y revisa entregas próximas incluso sin Wi-Fi.',
			},
			{
				value: '$0',
				title: 'Gratis cada semestre',
				body: 'Instálalo en macOS, Windows o Linux sin suscripción.',
			},
		],
		faqs: [
			{
				question: '¿Puedo archivar un semestre cuando terminen los finales?',
				answer:
					'Sí. Tu semestre es una carpeta normal de archivos Markdown y PDF que puedes guardar en cualquier disco o repositorio Git.',
			},
			{
				question: '¿La IA puede ayudarme a convertir un temario en tareas?',
				answer:
					'Sí. Pide al Chat extraer las fechas límite de una nota del curso a Tareas. Activa el modo Ask siempre que quieras confirmar cada creación.',
			},
			{
				question: '¿La búsqueda local lee dentro de las notas Markdown?',
				answer:
					'Sí. La búsqueda local cubre nombres de archivo, contenido de notas, tareas y proyectos totalmente sin conexión.',
			},
		],
		related: ['students', 'voice-workflows', 'solo'],
	},
	linux: {
		slug: 'linux',
		name: 'Usuarios de Linux',
		shortSummary:
			'Notas Markdown, tareas, calendario y Orbs libres en Rust nativo.',
		title: 'Notas, tareas, calendario y agentes de código abierto para Linux · Noura',
		description:
			'Usa un espacio nativo en Rust en Linux para carpetas Markdown planas, Tareas, Calendario, Chat y Orbs gratis con sincronización cifrada MIT entre Linux, macOS y Windows.',
		category: 'Perfiles',
		heading: ['Pensado en Linux primero.', 'Código abierto MIT y archivos locales.'],
		intro:
			'Linux tiene grandes editores de texto, pero faltaba una aplicación de escritorio bajo licencia MIT que reuniera carpetas Markdown planas, Tareas y Calendario nativos, agentes locales y sincronización cifrada multiplataforma. Noura llena ese hueco en Rust nativo.',
		setupNote: 'Configuración típica en Linux',
		plugins: ['Tareas', 'Proyectos', 'Calendario', 'Chat', 'Orbs'],
		syncSummary:
			'Sincronización cifrada Gratis (100 MB, dispositivos ilimitados) o servidor MIT autoalojado',
		visual: {
			kind: 'screen',
			file: 'calendar',
			alt: 'Interfaz nativa de Calendario y Tareas de Noura sobre archivos Markdown locales',
		},
		workflowsHeading: ['A la manera de Linux:', 'binario nativo y archivos planos.'],
		workflowsIntro:
			'Rendimiento ligero en Rust nativo combinado con carpetas abiertas compatibles con Neovim, Helix, VS Code y Git.',
		workflows: [
			{
				title: 'Tareas, Calendario y Orbs nativos gratis en Linux',
				body: 'Activa Tareas, Proyectos, Calendario, Chat y Orbs directamente en cualquier carpeta en lugar de encadenar scripts y apps separadas.',
			},
			{
				title: 'Binario rápido en Rust con bajo uso de memoria',
				body: 'Compilado nativamente en Rust para cambiar de carpeta, filtrar tareas y buscar notas al instante con mucha menos RAM que las apps web empaquetadas.',
			},
			{
				title: 'Sincronización entre Linux, macOS y Windows',
				body: 'Mantén al día tu estación Linux y tu portátil con el plan Gratis cifrado de extremo a extremo, o autoaloja el servidor MIT en tu propia máquina Linux.',
			},
			{
				title: 'Carpetas Markdown para cualquier editor',
				body: 'Edita notas en Neovim, Helix o VS Code y lleva cambios en Git. Borra la caché local de búsqueda cuando quieras y Noura reconstruye el estado desde el disco.',
			},
		],
		stepsHeading: ['Empieza en Linux', 'en dos minutos.'],
		steps: [
			{
				title: 'Abre cualquier carpeta Markdown',
				body: 'Descarga la versión nativa para Linux o compila desde el código MIT y apunta Noura a un directorio local.',
			},
			{
				title: 'Activa los plugins que necesites',
				body: 'Enciende Tareas, Calendario, Proyectos, Chat u Orbs por carpeta sin tocar tus directorios simples de notas.',
			},
			{
				title: 'Elige Gratis cifrado o autoalojamiento',
				body: 'Sincroniza dispositivos ilimitados en Gratis (100 MB), Estándar ($4 USD/mes anual) o corre el servidor MIT en tu propia máquina.',
			},
		],
		guarantees: [
			{
				value: 'MIT',
				title: 'App y servidor de código abierto',
				body: 'Inspecciona, empaqueta, compila desde el código fuente y autoaloja tanto la app en Rust como el servidor de sincronización.',
			},
			{
				value: 'Rust',
				title: 'Velocidad nativa sobre archivos locales',
				body: 'Corre sin conexión directo sobre tu sistema de archivos con bajo consumo de memoria y búsqueda rápida.',
			},
		],
		faqs: [
			{
				question: '¿Por qué Noura pone tanto foco en Linux?',
				answer:
					'Noura empezó en Linux porque faltaba una aplicación libre bajo licencia MIT que uniera carpetas Markdown planas con Tareas, Calendario, agentes locales y sincronización multidispositivo.',
			},
			{
				question: '¿Puedo autoalojar la sincronización en mi servidor Linux?',
				answer:
					'Sí. El servidor de sincronización bajo licencia MIT corre en tu propio equipo Linux y guarda solo datos cifrados de extremo a extremo.',
			},
			{
				question: '¿Puedo editar las mismas notas Markdown desde Neovim o Vim?',
				answer:
					'Sí. Noura vigila cambios externos en el disco, conserva sin cambios byte a byte las notas intactas y sigue movimientos mediante IDs estables.',
			},
		],
		related: ['developers', 'privacy', 'local-ai'],
	},
};

export const solutionPages: Record<
	SolutionSlug,
	Record<Locale, SolutionDetailData>
> = Object.fromEntries(
	solutionSlugs.map((slug) => [slug, { en: en[slug], fr: fr[slug], es: es[slug] }]),
) as Record<SolutionSlug, Record<Locale, SolutionDetailData>>;
