/**
 * Copy for the Product hub page (EN, FR, and ES).
 * Every claim reflects shipped Noura features in this repository.
 */
import type { Component } from 'svelte';
import type { PartName } from '$lib/components/AppPart.svelte';
import type { Locale } from '$lib/i18n';
import type { ProductSlug } from '$lib/product-pages';

import CalendarIcon from '$lib/components/icons/calendar.svelte';
import CheckSquareIcon from '$lib/components/icons/check-square.svelte';
import CodeIcon from '$lib/components/icons/code.svelte';
import MessageSquareIcon from '$lib/components/icons/message-square.svelte';
import MicIcon from '$lib/components/icons/mic.svelte';
import OrbIcon from '$lib/components/icons/orb.svelte';
import PlugIcon from '$lib/components/icons/plug.svelte';
import RefreshCwIcon from '$lib/components/icons/refresh-cw.svelte';
import StickyNoteIcon from '$lib/components/icons/sticky-note.svelte';

export interface ProductAnchor {
	id: string;
	label: string;
	icon: Component;
}

export interface BentoFeature {
	id: ProductSlug;
	kicker: string;
	title: string;
	body: string;
	part: PartName | 'orbs-preview';
	chips: ReadonlyArray<string>;
}

export interface WorkflowStep {
	id: string;
	kicker: string;
	title: string;
	body: string;
	screen: 'files' | 'tasks' | 'calendar' | 'ai';
	alt: string;
}

export interface AiFeatureCard {
	id: string;
	slug: ProductSlug;
	icon: Component;
	label: string;
	title: string;
	body: string;
	facts: ReadonlyArray<string>;
}

export interface PlatformTab {
	id: 'plugins' | 'mcp' | 'sync';
	label: string;
	icon: Component;
	kicker: string;
	title: string;
	body: string;
	steps: ReadonlyArray<{ title: string; detail: string }>;
	part?: PartName;
	codeTitle?: string;
	code?: string;
	link?: { label: string; target: 'pricing' | 'selfHosting' | 'pluginsDocs' };
}

export interface MatrixGroup {
	heading: string;
	items: ReadonlyArray<{
		name: string;
		detail: string;
		slug: ProductSlug;
	}>;
}

export interface ProductFaq {
	question: string;
	answer: string;
}

export interface ProductCopy {
	title: string;
	description: string;
	eyebrow: string;
	heading: [string, string];
	intro: string;
	primaryCta: string;
	secondaryCta: string;
	heroAlt: string;
	anchorsLabel: string;
	anchors: ReadonlyArray<ProductAnchor>;
	bentoLead: [string, string];
	bentoCards: ReadonlyArray<BentoFeature>;
	flowKicker: string;
	flowHeading: [string, string];
	flowIntro: string;
	flowSteps: ReadonlyArray<WorkflowStep>;
	aiKicker: string;
	aiHeading: [string, string];
	aiIntro: string;
	aiCards: ReadonlyArray<AiFeatureCard>;
	platformKicker: string;
	platformHeading: [string, string];
	platformIntro: string;
	platformTabs: ReadonlyArray<PlatformTab>;
	copyLabel: string;
	copiedLabel: string;
	matrixKicker: string;
	matrixHeading: [string, string];
	matrixGroups: ReadonlyArray<MatrixGroup>;
	faqKicker: string;
	faqHeading: string;
	faqs: ReadonlyArray<ProductFaq>;
	ctaHeading: [string, string];
	ctaBody: string;
	ctaDownload: string;
	ctaSolutions: string;
	ctaPricing: string;
}

const en: ProductCopy = {
	title: 'Open Workspace for Teams, AI Agents & Plugins · Noura',
	description:
		'One open Markdown workspace where teams and long-running AI agents work together. Eight built-in plugins for tasks, projects, calendar, graph, voice, Chat, and Orbs, plus encrypted sync under the MIT license.',
	eyebrow: 'Noura desktop',
	heading: ['One open workspace', 'for teams and AI agents.'],
	intro:
		'Keep notes, tasks, projects, schedules, call transcripts, and long-running agents as plain Markdown files in one folder you own. Eight modular plugins ship built in today, and you can add custom plugins or ask Chat to build new ones offline.',
	primaryCta: 'Download Noura',
	secondaryCta: 'See sync plans',
	heroAlt:
		'Noura desktop showing a Markdown note open beside the workspace file sidebar',
	anchorsLabel: 'Jump to section',
	anchors: [
		{ id: 'orbs', label: 'Orbs', icon: OrbIcon },
		{ id: 'notes', label: 'Notes & files', icon: StickyNoteIcon },
		{ id: 'tasks', label: 'Tasks & projects', icon: CheckSquareIcon },
		{ id: 'calendar', label: 'Calendar', icon: CalendarIcon },
		{ id: 'ai', label: 'Chat', icon: MessageSquareIcon },
		{ id: 'speech', label: 'Voice', icon: MicIcon },
		{ id: 'plugins', label: 'Plugins & MCP', icon: PlugIcon },
		{ id: 'sync', label: 'Sync', icon: RefreshCwIcon },
	],
	bentoLead: [
		'One open folder at the core.',
		'Eight modular plugins ready to go.',
	],
	bentoCards: [
		{
			id: 'notes',
			kicker: 'Core · Shared Markdown folder',
			title: 'Notes, docs, and PDFs in one open folder',
			body: 'Write specs and meeting notes beside reference PDFs and images. Links survive moves and renames, external edits reload safely, and AI agents read every file directly.',
			part: 'file-tree',
			chips: ['Plain Markdown', 'PDFs & images'],
		},
		{
			id: 'tasks',
			kicker: 'Built-in plugins · Tasks & projects',
			title: 'Tasks and boards humans and agents share',
			body: 'Capture action items with owners, priorities, and due dates, then track deliverables on project boards. Every task and project saves as its own readable Markdown file.',
			part: 'task-rows',
			chips: ['Tasks', 'Project boards'],
		},
		{
			id: 'calendar',
			kicker: 'Built-in plugin · Calendar',
			title: 'Events and due tasks on the same grid',
			body: 'Switch between month, week, and day views offline on macOS, Windows, and Linux. Dated tasks appear automatically beside your meetings so overloaded days stand out early.',
			part: 'calendar-day',
			chips: ['Month / Week / Day', 'Offline'],
		},
		{
			id: 'orbs',
			kicker: 'Built-in plugin · Autonomous agents',
			title: 'Long-running Orbs',
			body: 'Delegate daily briefings, file-watched triage, and meeting follow-ups to Orbs defined in Markdown. Each Orb runs commands in an OS sandbox and pauses for device-signed approval before risky steps.',
			part: 'orbs-preview',
			chips: ['Schedules & watchers', 'Device approvals'],
		},
	],
	flowKicker: 'How it works',
	flowHeading: ['One shared Markdown folder', 'for your team and agents.'],
	flowIntro:
		'Start with ordinary notes and enable eight built-in plugins for tasks, projects, calendar, graph, dictation, transcription, Chat, and Orbs. Every tool works on the exact same plain Markdown files on disk.',
	flowSteps: [
		{
			id: 'flow-files',
			kicker: '01 · Own',
			title: 'Start with a normal folder on disk',
			body: 'Pick any folder on your computer. Edit files inside Noura, Git, Finder, or another text editor. Every edit reaches disk durably before Noura reports a save.',
			screen: 'files',
			alt: 'The Website relaunch note open in Noura beside the sidebar folder tree',
		},
		{
			id: 'flow-tasks',
			kicker: '02 · Coordinate',
			title: 'Turn meetings and docs into tracked work',
			body: 'Group tasks by due date or project stage and inspect owners and details in a side pane while the project list stays open.',
			screen: 'tasks',
			alt: 'Spring launch project tasks grouped by due date with a detail pane beside them',
		},
		{
			id: 'flow-calendar',
			kicker: '03 · Schedule',
			title: 'See deadlines beside team meetings',
			body: 'Tasks with due dates appear right on your month, week, and day calendar alongside events so everyone spots overloaded days early.',
			screen: 'calendar',
			alt: 'Noura calendar month view displaying scheduled events and tasks due on each date',
		},
		{
			id: 'flow-ai',
			kicker: '04 · Delegate',
			title: 'Let Chat and Orbs work in the same folder',
			body: 'Work interactively in Chat or hand recurring schedules and file watchers to Orbs using your own API keys, ChatGPT Plus or Pro, or local Ollama models.',
			screen: 'ai',
			alt: 'An AI chat in Noura turning open questions from a note into a scheduled task',
		},
	],
	aiKicker: 'Chat, Orbs & Voice',
	aiHeading: ['Everything is Markdown.', 'Chat and Orbs act across all of it.'],
	aiIntro:
		'Because every note, task, project, calendar event, and transcript is plain Markdown in one folder, Chat and Orbs work directly on your real company or personal context with zero AI credit tax. Voice dictation and meeting transcription run on your hardware.',
	aiCards: [
		{
			id: 'ai',
			slug: 'ai',
			icon: MessageSquareIcon,
			label: 'Interactive Chat',
			title: 'Work directly on your folder in Chat',
			body: 'Open Chat to edit notes, create tasks, run sandboxed commands, connect external tools over Code Mode MCP, or ask Noura to build and compile a new sandboxed plugin offline. Connect 300+ providers, ChatGPT Plus or Pro, or local Ollama models.',
			facts: [
				'Chat logs save as plain Markdown; API keys stay in your OS keychain.',
				'Auto mode asks before deleting files, widening scope, or hitting a new host.',
				'Zero AI credit markup from Noura, plus keyless web search with sources.',
			],
		},
		{
			id: 'ai-orbs',
			slug: 'orbs',
			icon: OrbIcon,
			label: 'Long-running Orbs',
			title: 'Proactive agents stored as Markdown files',
			body: 'Define an Orb in plain Markdown to run on schedules, watch files, or follow up after meeting transcriptions finish. Orbs keep persistent Markdown memory, run inside an OS sandbox, pause behind device-signed approvals, and support remote review from mobile.',
			facts: [
				'Inspect, edit, or version every Orb and its memory file in Git.',
				'Device-signed approval gates and Undo run keep risky steps under your control.',
				'Sends context only to the provider you choose, or stays offline with Ollama.',
			],
		},
		{
			id: 'speech',
			slug: 'transcription',
			icon: MicIcon,
			label: 'Dictation & transcription',
			title: 'On-device voice for notes and meetings',
			body: 'Download local speech-to-text models onto your computer to dictate into Noura or other desktop apps, and capture microphone plus system audio into Markdown transcripts with zero cloud bots.',
			facts: [
				'Audio capture and transcription run on your hardware with local models.',
				'Trigger an Orb when a transcript finishes to extract tasks right away.',
			],
		},
	],
	platformKicker: 'Open platform',
	platformHeading: ['Modular by design.', 'Synced with zero knowledge.'],
	platformIntro:
		'Both the desktop app and the sync server ship under the MIT license. Pick a layer below to see how sandboxed plugins, two-way MCP, and end-to-end encrypted sync work together.',
	platformTabs: [
		{
			id: 'plugins',
			label: 'Modular plugins',
			icon: PlugIcon,
			kicker: 'Sandboxed plugins',
			title: 'Eight built-in plugins, plus custom ones you or Chat build',
			body: 'Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs ship built in today on the same sandboxed plugin boundary. Every plugin saves ordinary Markdown in your folder. That same boundary is designed to grow toward future team chat, calls, and custom company tools over time.',
			steps: [
				{
					title: 'Toggle per folder',
					detail:
						'Open Settings > Plugins to turn modules on for a team workspace and off for a personal notebook. Hiding a plugin leaves its Markdown files intact.',
				},
				{
					title: 'Ask Chat to build new plugins',
					detail:
						'Describe any tool or app you want, from a Pomodoro timer to an internal tracker. Chat writes, compiles offline with zero developer setup, and stages a sandboxed plugin for your approval.',
				},
				{
					title: 'Write or install sandboxed plugins',
					detail:
						'Developers can also build plugins in TypeScript or Rust, or install community plugins from a folder or GitHub after reviewing every requested permission.',
				},
			],
			part: 'plugins',
			link: { label: 'Read the plugin guide', target: 'pluginsDocs' },
		},
		{
			id: 'mcp',
			label: 'Two-way MCP',
			icon: CodeIcon,
			kicker: 'Model Context Protocol',
			title: 'Connect external tools to Orbs, and coding agents to your folder',
			body: 'Noura speaks MCP in both directions. Outbound Code Mode MCP lets Chat and Orbs discover and call external work tools on demand without dumping huge schemas into context, while the built-in MCP server opens your local Markdown folder to external coding agents.',
			steps: [
				{
					title: 'Outbound Code Mode MCP',
					detail:
						'Chat and Orbs search and call external tools only when a task needs them. Model context stays lean, and API credentials stay inside your OS keychain.',
				},
				{
					title: 'Built-in inbound MCP server',
					detail:
						'Copy one local config from Settings to let Claude Desktop, Cursor, or custom coding agents read and update notes and tasks through shared core services.',
				},
				{
					title: 'Clear trust boundaries',
					detail:
						'Outbound calls follow Noura approval gates. External clients connected to the inbound MCP server run without per-call prompts, so connect tools you trust.',
				},
			],
			part: 'mcp',
		},
		{
			id: 'sync',
			label: 'Encrypted sync',
			icon: RefreshCwIcon,
			kicker: 'End-to-end encrypted',
			title: 'Sync across devices and teams, or self-host free',
			body: 'Local workspaces need no account. Turn on zero-knowledge encrypted sync to keep folders updated across macOS, Windows, and Linux and share with up to 20 members under one owner plan.',
			steps: [
				{
					title: 'Encrypted before upload',
					detail:
						'Your devices encrypt every file before it leaves disk. Encryption keys stay on member devices and never reach our servers.',
				},
				{
					title: 'One owner plan covers the team',
					detail:
						'Free covers 1 workspace, 100 MB, unlimited devices, and 4 members. Standard ($4/mo yearly) covers 1 GB and 20 members; Plus ($8/mo yearly) covers 10 workspaces and 10 GB (up to 100 GB available).',
				},
				{
					title: 'Self-host under the MIT license',
					detail:
						'Run the open-source sync server on your own machine or company server with zero license fees.',
				},
			],
			codeTitle: 'Self-hosted sync server',
			code: `git clone https://github.com/lobbystack/noura.git
cd noura
cargo run -p sync-server -- --help`,
			link: { label: 'Compare sync plans', target: 'pricing' },
		},
	],
	copyLabel: 'Copy',
	copiedLabel: 'Copied',
	matrixKicker: 'Feature directory',
	matrixHeading: ['Shipped in Noura today.', 'Open any page to inspect it.'],
	matrixGroups: [
		{
			heading: 'AI, Orbs & voice',
			items: [
				{
					name: 'Orbs',
					detail:
						'Long-running Markdown agents with schedules, watchers, and device approvals.',
					slug: 'orbs',
				},
				{
					name: 'Interactive Chat',
					detail:
						'Sandboxed commands, plugin creation, and 300+ models, Ollama, or ChatGPT.',
					slug: 'ai',
				},
				{
					name: 'Local dictation',
					detail: 'On-device speech-to-text into Noura or other desktop apps.',
					slug: 'dictation',
				},
				{
					name: 'Meeting transcription',
					detail: 'Microphone and system audio capture with local models.',
					slug: 'transcription',
				},
			],
		},
		{
			heading: 'Shared workspace',
			items: [
				{
					name: 'Notes & docs',
					detail: 'Plain Markdown files your team and agents edit directly.',
					slug: 'notes',
				},
				{
					name: 'Files & PDFs',
					detail: 'Read PDFs and images beside notes with safe external edits.',
					slug: 'files',
				},
				{
					name: 'Full-text search',
					detail: 'Instant offline lookup across filenames, notes, and tasks.',
					slug: 'search',
				},
			],
		},
		{
			heading: 'Team planning',
			items: [
				{
					name: 'Tasks',
					detail: 'Owners, priorities, due dates, and source note links in Markdown.',
					slug: 'tasks',
				},
				{
					name: 'Project boards',
					detail: 'Track stages and deliverables across linked Markdown files.',
					slug: 'projects',
				},
				{
					name: 'Calendar views',
					detail: 'Month, week, and day views with events and due tasks.',
					slug: 'calendar',
				},
			],
		},
		{
			heading: 'Platform & sync',
			items: [
				{
					name: 'Sandboxed plugins',
					detail: 'Permission-checked plugins built by Chat, TypeScript, or Rust.',
					slug: 'plugins',
				},
				{
					name: 'Two-way MCP',
					detail: 'Outbound Code Mode MCP plus built-in server for coding agents.',
					slug: 'mcp',
				},
				{
					name: 'Encrypted sync',
					detail: 'Zero-knowledge sync for up to 20 members or MIT self-hosting.',
					slug: 'sync',
				},
			],
		},
	],
	faqKicker: 'Questions',
	faqHeading: 'Details before you install.',
	faqs: [
		{
			question: 'Does Noura work without an account or internet connection?',
			answer:
				'Yes. Install the desktop app on macOS, Windows, or Linux and open any local folder. You need an account only if you turn on hosted encrypted sync.',
		},
		{
			question: 'What happens to my files if I stop using Noura?',
			answer:
				'Every note, task, project, transcript, chat log, and Orb memory file stays on disk as ordinary Markdown in the folder you chose. Open your folder in any text editor or back it up with Git anytime.',
		},
		{
			question: 'Can I turn off Chat, Orbs, voice, or project boards?',
			answer:
				'Yes. Open Settings > Plugins and switch off any built-in plugin per workspace. Turning a plugin off hides its interface and leaves all of its Markdown files intact on disk.',
		},
		{
			question: 'Can Noura grow beyond the eight built-in plugins?',
			answer:
				'Yes. Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs ship built in today. Describe any custom tool or app in Chat to write, compile offline, and stage a new sandboxed plugin for your approval, install community plugins, or write your own in TypeScript or Rust. The same plugin boundary is also designed to support future team communication plugins such as team chat and calls in the same Markdown folder.',
		},
		{
			question: 'Where do my AI API keys live, and does Noura charge AI credits?',
			answer:
				'Noura stores API keys in your operating system keychain and never writes them to workspace files, caches, or sync backups. You bring your own provider keys, ChatGPT Plus or Pro plan, or local Ollama models with zero AI credit markup from Noura.',
		},
	],
	ctaHeading: ['Move your work into an open folder.', 'Add plugins as you grow.'],
	ctaBody:
		'Download Noura free under the MIT license for macOS, Windows, or Linux. Local workspaces need no account.',
	ctaDownload: 'Download Noura',
	ctaSolutions: 'Explore solutions',
	ctaPricing: 'View pricing',
};

const fr: ProductCopy = {
	title: 'Produit : espace ouvert pour équipes, agents IA et extensions · Noura',
	description:
		'Un espace Markdown ouvert où votre équipe et vos agents IA autonomes travaillent ensemble. Huit extensions intégrées pour tâches, projets, calendrier, graphe, voix, Chat et Orbs, avec synchro chiffrée sous licence MIT.',
	eyebrow: 'Noura bureau',
	heading: ['Un espace ouvert', 'pour équipes et agents IA.'],
	intro:
		'Réunissez notes, tâches, projets, horaires, transcriptions et agents autonomes en fichiers Markdown ordinaires dans un dossier à vous. Huit extensions modulaires sont intégrées dès le départ, et vous pouvez en ajouter ou demander au Chat d’en créer hors ligne.',
	primaryCta: 'Télécharger Noura',
	secondaryCta: 'Voir les tarifs',
	heroAlt:
		'Noura affichant une note Markdown ouverte à côté de l’arborescence des dossiers',
	anchorsLabel: 'Aller à une section',
	anchors: [
		{ id: 'orbs', label: 'Orbs', icon: OrbIcon },
		{ id: 'notes', label: 'Notes et fichiers', icon: StickyNoteIcon },
		{ id: 'tasks', label: 'Tâches et projets', icon: CheckSquareIcon },
		{ id: 'calendar', label: 'Calendrier', icon: CalendarIcon },
		{ id: 'ai', label: 'Chat', icon: MessageSquareIcon },
		{ id: 'speech', label: 'Voix', icon: MicIcon },
		{ id: 'plugins', label: 'Extensions et MCP', icon: PlugIcon },
		{ id: 'sync', label: 'Synchro', icon: RefreshCwIcon },
	],
	bentoLead: [
		'Un dossier ouvert au cœur.',
		'Huit extensions modulaires prêtes à servir.',
	],
	bentoCards: [
		{
			id: 'notes',
			kicker: 'Cœur · Dossier Markdown partagé',
			title: 'Notes, documents et PDF dans un dossier ouvert',
			body: 'Rédigez cahiers et comptes rendus à côté de vos PDF et images de référence. Vos liens résistent aux déplacements, les éditions externes se rechargent proprement et vos agents lisent chaque fichier directement.',
			part: 'file-tree',
			chips: ['Markdown ordinaire', 'PDF et images'],
		},
		{
			id: 'tasks',
			kicker: 'Extensions intégrées · Tâches et projets',
			title: 'Tâches et tableaux partagés avec vos agents',
			body: 'Suivez responsables, priorités et échéances, puis faites avancer vos livrables sur des tableaux de projet. Chaque tâche et chaque projet s’enregistre comme son propre fichier Markdown lisible.',
			part: 'task-rows',
			chips: ['Tâches', 'Tableaux de projet'],
		},
		{
			id: 'calendar',
			kicker: 'Extension intégrée · Calendrier',
			title: 'Événements et échéances sur la même grille',
			body: 'Alternez entre les vues mois, semaine et jour hors ligne sur macOS, Windows et Linux. Les tâches datées s’affichent automatiquement près de vos réunions pour repérer vite les journées chargées.',
			part: 'calendar-day',
			chips: ['Mois / Semaine / Jour', 'Hors ligne'],
		},
		{
			id: 'orbs',
			kicker: 'Extension intégrée · Agents autonomes',
			title: 'Orbs autonomes dans la durée',
			body: 'Confiez vos points du matin, le tri de fichiers et les suivis de réunion à des Orbs définis en Markdown. Chaque Orb exécute ses commandes en bac à sable système et demande une approbation signée sur votre appareil avant tout geste risqué.',
			part: 'orbs-preview',
			chips: ['Horaires et fichiers', 'Approbations signées'],
		},
	],
	flowKicker: 'Fonctionnement',
	flowHeading: [
		'Un dossier Markdown partagé',
		'pour votre équipe et vos agents.',
	],
	flowIntro:
		'Démarrez avec vos notes et activez huit extensions intégrées pour tâches, projets, calendrier, graphe, dictée, transcription, Chat et Orbs. Chaque outil agit sur les mêmes fichiers Markdown ordinaires sur votre disque.',
	flowSteps: [
		{
			id: 'flow-files',
			kicker: '01 · Posséder',
			title: 'Partez d’un dossier ordinaire sur votre disque',
			body: 'Choisissez n’importe quel dossier. Modifiez vos fichiers dans Noura, Git, le Finder ou un autre éditeur. Chaque modification atteint le disque avant que Noura confirme la sauvegarde.',
			screen: 'files',
			alt: 'Note ouverte dans l’éditeur Markdown de Noura à côté des dossiers de la barre latérale',
		},
		{
			id: 'flow-tasks',
			kicker: '02 · Coordonner',
			title: 'Transformez réunions et documents en tâches suivies',
			body: 'Regroupez les tâches par date d’échéance ou par étape et consultez responsables et détails dans un panneau latéral pendant que la liste du projet reste visible.',
			screen: 'tasks',
			alt: 'Tâches de projet groupées par date d’échéance dans Noura avec panneau de détail ouvert',
		},
		{
			id: 'flow-calendar',
			kicker: '03 · Planifier',
			title: 'Voyez vos échéances à côté des réunions d’équipe',
			body: 'Les tâches assorties d’une échéance apparaissent dans les vues mois, semaine et jour avec vos événements pour repérer les semaines chargées.',
			screen: 'calendar',
			alt: 'Vue mensuelle du calendrier Noura présentant événements et tâches dues',
		},
		{
			id: 'flow-ai',
			kicker: '04 · Déléguer',
			title: 'Laissez le Chat et les Orbs agir dans le même dossier',
			body: 'Travaillez en direct dans le Chat ou confiez vos horaires et dossiers surveillés aux Orbs avec vos propres clés API, ChatGPT Plus ou Pro, ou Ollama en local.',
			screen: 'ai',
			alt: 'Clavardage IA dans Noura transformant des questions d’une note en tâche planifiée',
		},
	],
	aiKicker: 'Chat, Orbs et voix',
	aiHeading: ['Tout est en Markdown.', 'Le Chat et les Orbs agissent partout.'],
	aiIntro:
		'Comme chaque note, tâche, projet, événement et transcription vit en Markdown dans un seul dossier, le Chat et les Orbs travaillent directement sur votre contexte réel avec zéro taxe en crédits IA. La dictée et la transcription restent sur votre ordinateur.',
	aiCards: [
		{
			id: 'ai',
			slug: 'ai',
			icon: MessageSquareIcon,
			label: 'Chat interactif',
			title: 'Agissez directement sur votre dossier dans le Chat',
			body: 'Ouvrez le Chat pour modifier des notes, créer des tâches, exécuter des commandes en bac à sable, joindre vos outils externes via MCP en mode code ou demander à Noura de compiler une nouvelle extension isolée hors ligne. Branchez plus de 300 fournisseurs, ChatGPT Plus ou Pro, ou Ollama en local.',
			facts: [
				'Les conversations s’enregistrent en Markdown; vos clés API restent dans le trousseau système.',
				'Le mode Auto demande avant de supprimer, d’élargir la portée ou de joindre un nouvel hôte.',
				'Zéro marge sur les jetons IA, plus recherche web sans clé avec sources citées.',
			],
		},
		{
			id: 'ai-orbs',
			slug: 'orbs',
			icon: OrbIcon,
			label: 'Orbs autonomes',
			title: 'Des agents proactifs stockés en fichiers Markdown',
			body: 'Définissez un Orb en Markdown pour tourner selon un horaire, surveiller vos fichiers ou faire le suivi après une transcription. Chaque Orb garde une mémoire persistante en Markdown, tourne en bac à sable système, pause devant une approbation signée et se pilote depuis votre téléphone.',
			facts: [
				'Relisez, modifiez ou versionnez chaque Orb et sa mémoire dans Git.',
				'Les approbations signées par l’appareil et l’annulation d’exécution gardent chaque geste sous contrôle.',
				'Envoie le contexte au seul fournisseur choisi, ou reste hors ligne avec Ollama.',
			],
		},
		{
			id: 'speech',
			slug: 'transcription',
			icon: MicIcon,
			label: 'Dictée et transcription',
			title: 'Reconnaissance vocale locale pour notes et appels',
			body: 'Téléchargez des modèles vocaux sur votre poste pour dicter dans Noura ou d’autres logiciels, et captez micro plus audio système en transcriptions Markdown sans aucun robot infonuagique.',
			facts: [
				'La capture et la transcription tournent sur votre machine avec des modèles locaux.',
				'Déclenchez un Orb dès la fin d’une transcription pour extraire les suivis.',
			],
		},
	],
	platformKicker: 'Plateforme ouverte',
	platformHeading: [
		'Modulaire par conception.',
		'Synchronisé à connaissance nulle.',
	],
	platformIntro:
		'L’application de bureau et le serveur de synchronisation sont publiés sous licence MIT. Choisissez un volet ci-dessous pour voir comment fonctionnent les extensions isolées, MCP bidirectionnel et la synchro chiffrée.',
	platformTabs: [
		{
			id: 'plugins',
			label: 'Extensions modulaires',
			icon: PlugIcon,
			kicker: 'Extensions isolées',
			title: 'Huit extensions intégrées, plus celles que vous ou le Chat créez',
			body: 'Tâches, Projets, Calendrier, Graphe, Dictée, Transcription, Chat et Orbs sont livrés d’emblée sur la même frontière d’extensions isolées. Chaque extension enregistre du Markdown ordinaire dans votre dossier. Cette même base est conçue pour accueillir à terme des extensions de clavardage d’équipe, d’appels et d’outils internes.',
			steps: [
				{
					title: 'Activer par dossier',
					detail:
						'Ouvrez Paramètres > Extensions pour activer des modules dans un espace d’équipe et les laisser éteints dans un carnet personnel. Masquer une extension laisse ses fichiers Markdown intacts.',
				},
				{
					title: 'Demander au Chat de bâtir une extension',
					detail:
						'Décrivez l’outil qu’il manque à votre équipe. Le Chat écrit, compile hors ligne sans outil de développement et prépare une extension isolée à approuver.',
				},
				{
					title: 'Écrire ou installer des extensions isolées',
					detail:
						'Les développeurs peuvent aussi créer des extensions en TypeScript ou Rust, ou en installer depuis un dossier ou GitHub après revue de chaque permission.',
				},
			],
			part: 'plugins',
			link: { label: 'Lire le guide des extensions', target: 'pluginsDocs' },
		},
		{
			id: 'mcp',
			label: 'MCP bidirectionnel',
			icon: CodeIcon,
			kicker: 'Model Context Protocol',
			title: 'Reliez vos outils aux Orbs, et vos agents de code à votre dossier',
			body: 'Noura parle MCP dans les deux sens. Côté sortant, MCP en mode code laisse le Chat et les Orbs chercher et appeler vos outils externes à la demande sans saturer le contexte; côté entrant, le serveur MCP intégré ouvre votre dossier Markdown à vos agents de code externes.',
			steps: [
				{
					title: 'Client sortant MCP en mode code',
					detail:
						'Le Chat et les Orbs découvrent et appellent vos outils externes au besoin seulement. Le contexte reste léger et vos identifiants demeurent dans le trousseau système.',
				},
				{
					title: 'Serveur MCP intégré',
					detail:
						'Copiez une configuration locale depuis Paramètres pour laisser Claude Desktop, Cursor ou vos agents lire et mettre à jour notes et tâches via les services partagés.',
				},
				{
					title: 'Frontières de confiance nettes',
					detail:
						'Les appels sortants passent par les approbations de Noura. Les clients externes branchés au serveur MCP agissent sans confirmation par appel, donc connectez des outils de confiance.',
				},
			],
			part: 'mcp',
		},
		{
			id: 'sync',
			label: 'Synchro chiffrée',
			icon: RefreshCwIcon,
			kicker: 'Chiffrement de bout en bout',
			title: 'Synchronisez appareils et équipes, ou auto-hébergez gratuitement',
			body: 'Les espaces locaux fonctionnent sans compte. Activez la synchronisation chiffrée à connaissance nulle pour garder vos dossiers à jour sur macOS, Windows et Linux jusqu’à 20 membres sous un seul forfait propriétaire.',
			steps: [
				{
					title: 'Chiffré avant l’envoi',
					detail:
						'Vos appareils chiffrent chaque fichier avant qu’il quitte le disque. Les clés restent sur les appareils des membres et ne rejoignent jamais nos serveurs.',
				},
				{
					title: 'Un seul forfait pour toute l’équipe',
					detail:
						'Gratuit couvre 1 espace, 100\u00a0Mo, appareils illimités et 4 membres. Standard (4\u00a0$ US/mois annuel) couvre 1\u00a0Go et 20 membres; Plus (8\u00a0$ US/mois annuel) couvre 10 espaces et 10\u00a0Go (jusqu’à 100\u00a0Go offerts).',
				},
				{
					title: 'Auto-hébergement sous licence MIT',
					detail:
						'Déployez le serveur de synchronisation libre sur votre propre poste ou serveur d’entreprise sans frais de licence.',
				},
			],
			codeTitle: 'Serveur de synchronisation auto-hébergé',
			code: `git clone https://github.com/lobbystack/noura.git
cd noura
cargo run -p sync-server -- --help`,
			link: { label: 'Comparer les forfaits', target: 'pricing' },
		},
	],
	copyLabel: 'Copier',
	copiedLabel: 'Copié',
	matrixKicker: 'Inventaire',
	matrixHeading: [
		'Livré dans Noura aujourd’hui.',
		'Ouvrez chaque page pour voir les détails.',
	],
	matrixGroups: [
		{
			heading: 'IA, Orbs et voix',
			items: [
				{
					name: 'Orbs',
					detail:
						'Agents Markdown autonomes avec horaires, surveillance de fichiers et approbations signées.',
					slug: 'orbs',
				},
				{
					name: 'Chat interactif',
					detail:
						'Commandes en bac à sable, création d’extensions et 300+ modèles, Ollama ou ChatGPT.',
					slug: 'ai',
				},
				{
					name: 'Dictée locale',
					detail: 'Reconnaissance vocale sur appareil dans Noura ou ailleurs.',
					slug: 'dictation',
				},
				{
					name: 'Transcription de réunions',
					detail: 'Micro et audio système traités avec des modèles locaux.',
					slug: 'transcription',
				},
			],
		},
		{
			heading: 'Espace partagé',
			items: [
				{
					name: 'Notes et docs',
					detail: 'Fichiers Markdown ordinaires modifiés par votre équipe et vos agents.',
					slug: 'notes',
				},
				{
					name: 'Fichiers et PDF',
					detail: 'Lisez PDF et images à côté des notes avec édition externe sûre.',
					slug: 'files',
				},
				{
					name: 'Recherche plein texte',
					detail: 'Repérage hors ligne instantané sur noms, notes et tâches.',
					slug: 'search',
				},
			],
		},
		{
			heading: 'Planification d’équipe',
			items: [
				{
					name: 'Tâches',
					detail: 'Responsables, priorités, échéances et liens vers la note source.',
					slug: 'tasks',
				},
				{
					name: 'Tableaux de projet',
					detail: 'Suivez étapes et livrables sur vos fichiers Markdown liés.',
					slug: 'projects',
				},
				{
					name: 'Vues calendrier',
					detail: 'Mois, semaine et jour avec événements et tâches dues.',
					slug: 'calendar',
				},
			],
		},
		{
			heading: 'Plateforme et synchro',
			items: [
				{
					name: 'Extensions isolées',
					detail: 'Modules à permissions vérifiées créés par le Chat, TypeScript ou Rust.',
					slug: 'plugins',
				},
				{
					name: 'MCP bidirectionnel',
					detail: 'Client sortant en mode code et serveur intégré pour agents externes.',
					slug: 'mcp',
				},
				{
					name: 'Synchro chiffrée',
					detail: 'Connaissance nulle jusqu’à 20 membres ou auto-hébergement MIT.',
					slug: 'sync',
				},
			],
		},
	],
	faqKicker: 'Questions',
	faqHeading: 'L’essentiel avant d’installer.',
	faqs: [
		{
			question: 'Noura fonctionne-t-il sans compte ni connexion Internet\u00a0?',
			answer:
				'Oui. Installez l’application sur macOS, Windows ou Linux et ouvrez n’importe quel dossier local. Un compte sert uniquement si vous activez la synchronisation chiffrée hébergée.',
		},
		{
			question: 'Qu’arrive-t-il à mes fichiers si j’arrête d’utiliser Noura\u00a0?',
			answer:
				'Chaque note, tâche, projet, transcription, historique de chat et mémoire d’Orb reste sur le disque en Markdown ordinaire dans le dossier choisi. Ouvrez votre dossier dans tout éditeur ou sauvegardez-le avec Git quand vous voulez.',
		},
		{
			question: 'Puis-je désactiver le Chat, les Orbs, la voix ou les projets\u00a0?',
			answer:
				'Oui. Ouvrez Paramètres > Extensions et désactivez toute extension intégrée dossier par dossier. Son interface disparaît et tous ses fichiers Markdown restent intacts sur le disque.',
		},
		{
			question: 'Noura peut-il aller au-delà des huit extensions intégrées\u00a0?',
			answer:
				'Oui. Tâches, Projets, Calendrier, Graphe, Dictée, Transcription, Chat et Orbs sont livrés d’emblée. Décrivez un besoin dans le Chat pour écrire, compiler hors ligne et préparer une extension isolée à approuver, installez des extensions communautaires ou écrivez les vôtres en TypeScript ou Rust. Cette même frontière d’extensions est conçue pour accueillir à terme des extensions de communication d’équipe comme le clavardage et les appels dans le même dossier Markdown.',
		},
		{
			question: 'Où vivent mes clés API et Noura facture-t-il des crédits IA\u00a0?',
			answer:
				'Noura range vos clés API dans le trousseau de votre système et ne les écrit jamais dans les fichiers de l’espace, les caches ni les sauvegardes. Vous utilisez vos propres clés, ChatGPT Plus ou Pro, ou Ollama en local avec zéro marge en crédits IA de la part de Noura.',
		},
	],
	ctaHeading: [
		'Passez votre travail dans un dossier ouvert.',
		'Ajoutez des extensions au besoin.',
	],
	ctaBody:
		'Téléchargez Noura gratuitement sous licence MIT sur macOS, Windows ou Linux. Aucun compte requis en local.',
	ctaDownload: 'Télécharger Noura',
	ctaSolutions: 'Voir les solutions',
	ctaPricing: 'Voir les tarifs',
};

const es: ProductCopy = {
	title: 'Producto: espacio abierto para equipos, agentes de IA y plugins · Noura',
	description:
		'Un espacio Markdown abierto donde tu equipo y tus agentes de IA trabajan juntos. Ocho plugins integrados para tareas, proyectos, calendario, grafo, voz, Chat y Orbs, con sincronización cifrada bajo licencia MIT.',
	eyebrow: 'Noura de escritorio',
	heading: ['Un espacio abierto', 'para equipos y agentes de IA.'],
	intro:
		'Reúne notas, tareas, proyectos, horarios, transcripciones y agentes autónomos en archivos Markdown planos dentro de una carpeta tuya. Ocho plugins modulares vienen integrados hoy, y puedes sumar plugins propios o pedirle al Chat que cree nuevos sin conexión.',
	primaryCta: 'Descargar Noura',
	secondaryCta: 'Ver planes de sincronización',
	heroAlt:
		'Noura de escritorio mostrando una nota Markdown abierta junto al árbol de carpetas del espacio',
	anchorsLabel: 'Ir a una sección',
	anchors: [
		{ id: 'orbs', label: 'Orbs', icon: OrbIcon },
		{ id: 'notes', label: 'Notas y archivos', icon: StickyNoteIcon },
		{ id: 'tasks', label: 'Tareas y proyectos', icon: CheckSquareIcon },
		{ id: 'calendar', label: 'Calendario', icon: CalendarIcon },
		{ id: 'ai', label: 'Chat', icon: MessageSquareIcon },
		{ id: 'speech', label: 'Voz', icon: MicIcon },
		{ id: 'plugins', label: 'Plugins y MCP', icon: PlugIcon },
		{ id: 'sync', label: 'Sincronización', icon: RefreshCwIcon },
	],
	bentoLead: [
		'Una carpeta abierta en el núcleo.',
		'Ocho plugins modulares listos para usar.',
	],
	bentoCards: [
		{
			id: 'notes',
			kicker: 'Núcleo · Carpeta Markdown compartida',
			title: 'Notas, documentos y PDF en una carpeta abierta',
			body: 'Escribe especificaciones y minutas junto a tus PDF e imágenes de referencia. Los enlaces sobreviven a movimientos y cambios de nombre, las ediciones externas se recargan de forma segura y tus agentes leen cada archivo directamente.',
			part: 'file-tree',
			chips: ['Markdown plano', 'PDF e imágenes'],
		},
		{
			id: 'tasks',
			kicker: 'Plugins integrados · Tareas y proyectos',
			title: 'Tareas y tableros para tu equipo y tus agentes',
			body: 'Registra pendientes con responsables, prioridades y fechas límite, y sigue entregables en tableros de proyecto. Cada tarea y proyecto se guarda en su propio archivo Markdown legible.',
			part: 'task-rows',
			chips: ['Tareas', 'Tableros de proyecto'],
		},
		{
			id: 'calendar',
			kicker: 'Plugin integrado · Calendario',
			title: 'Eventos y vencimientos en la misma vista',
			body: 'Cambia entre vistas de mes, semana y día sin conexión en macOS, Windows y Linux. Las tareas con fecha aparecen automáticamente junto a tus reuniones para detectar días saturados a tiempo.',
			part: 'calendar-day',
			chips: ['Mes / Semana / Día', 'Sin conexión'],
		},
		{
			id: 'orbs',
			kicker: 'Plugin integrado · Agentes autónomos',
			title: 'Orbs autónomos de larga duración',
			body: 'Delega resúmenes diarios, clasificación al cambiar archivos y seguimientos de reuniones a Orbs definidos en Markdown. Cada Orb ejecuta comandos en un entorno aislado del sistema y pausa para pedir aprobación firmada en tu dispositivo ante pasos riesgosos.',
			part: 'orbs-preview',
			chips: ['Horarios y eventos', 'Aprobación firmada'],
		},
	],
	flowKicker: 'Cómo funciona',
	flowHeading: ['Una carpeta Markdown compartida', 'para tu equipo y tus agentes.'],
	flowIntro:
		'Empieza con notas normales y activa ocho plugins integrados para tareas, proyectos, calendario, grafo, dictado, transcripción, Chat y Orbs. Cada herramienta actúa sobre los mismos archivos Markdown planos en tu disco.',
	flowSteps: [
		{
			id: 'flow-files',
			kicker: '01 · Poseer',
			title: 'Empieza con una carpeta normal en tu disco',
			body: 'Elige cualquier carpeta en tu equipo. Edita archivos dentro de Noura, Git, Finder o cualquier otro editor. Cada cambio se guarda en disco antes de que Noura confirme la escritura.',
			screen: 'files',
			alt: 'Nota abierta en Noura junto al árbol de carpetas en la barra lateral',
		},
		{
			id: 'flow-tasks',
			kicker: '02 · Coordinar',
			title: 'Convierte reuniones y documentos en trabajo seguido',
			body: 'Agrupa tareas por fecha límite o etapa del proyecto y revisa responsables y detalles en un panel lateral mientras la lista del proyecto sigue abierta.',
			screen: 'tasks',
			alt: 'Tareas de un proyecto agrupadas por fecha límite con panel de detalles al lado',
		},
		{
			id: 'flow-calendar',
			kicker: '03 · Programar',
			title: 'Ve las entregas junto a las reuniones del equipo',
			body: 'Las tareas con fecha límite aparecen en las vistas de mes, semana y día junto a tus eventos para detectar días cargados con anticipación.',
			screen: 'calendar',
			alt: 'Vista mensual del calendario de Noura mostrando eventos programados y tareas por vencer',
		},
		{
			id: 'flow-ai',
			kicker: '04 · Delegar',
			title: 'Deja que el Chat y los Orbs trabajen en la misma carpeta',
			body: 'Trabaja en directo desde el Chat o delega horarios y carpetas vigiladas a Orbs usando tus propias claves API, ChatGPT Plus o Pro, o modelos locales de Ollama.',
			screen: 'ai',
			alt: 'Chat de IA en Noura convirtiendo preguntas abiertas de una nota en una tarea programada',
		},
	],
	aiKicker: 'Chat, Orbs y voz',
	aiHeading: ['Todo es Markdown.', 'El Chat y los Orbs actúan en todo.'],
	aiIntro:
		'Como cada nota, tarea, proyecto, evento y transcripción es Markdown plano en una carpeta, el Chat y los Orbs actúan directo sobre el contexto real de tu empresa o trabajo personal con cero impuesto por créditos de IA. El dictado y la transcripción corren en tu hardware.',
	aiCards: [
		{
			id: 'ai',
			slug: 'ai',
			icon: MessageSquareIcon,
			label: 'Chat interactivo',
			title: 'Trabaja directo sobre tu carpeta en el Chat',
			body: 'Abre el Chat para editar notas, crear tareas, ejecutar comandos en un entorno aislado, conectar herramientas externas con MCP en modo código o pedirle a Noura que compile un nuevo plugin aislado sin conexión. Conecta más de 300 proveedores, ChatGPT Plus o Pro, u Ollama en local.',
			facts: [
				'El historial se guarda en Markdown plano; tus claves API quedan en el llavero del sistema.',
				'El modo Auto pregunta antes de borrar archivos, ampliar el alcance o contactar un sitio nuevo.',
				'Cero margen en tokens de IA, más búsqueda web sin clave con fuentes citadas.',
			],
		},
		{
			id: 'ai-orbs',
			slug: 'orbs',
			icon: OrbIcon,
			label: 'Orbs autónomos',
			title: 'Agentes proactivos guardados en archivos Markdown',
			body: 'Define un Orb en Markdown para correr según un horario, vigilar archivos o dar seguimiento al terminar una transcripción. Los Orbs guardan memoria persistente en Markdown, corren en un entorno aislado, pausan ante aprobaciones firmadas y se revisan también desde el móvil.',
			facts: [
				'Inspecciona, edita o versiona cada Orb y su archivo de memoria en Git.',
				'Las aprobaciones firmadas por tu dispositivo y Deshacer mantienen el control en cada paso.',
				'Envía contexto solo al proveedor elegido, o trabaja sin conexión con Ollama.',
			],
		},
		{
			id: 'speech',
			slug: 'transcription',
			icon: MicIcon,
			label: 'Dictado y transcripción',
			title: 'Voz en tu dispositivo para notas y reuniones',
			body: 'Descarga modelos locales de voz a texto en tu equipo para dictar en Noura u otras apps, y captura micrófono más audio del sistema en transcripciones Markdown sin bots en la nube.',
			facts: [
				'La captura y la transcripción corren en tu propio equipo con modelos locales.',
				'Dispara un Orb al terminar una transcripción para registrar tareas al instante.',
			],
		},
	],
	platformKicker: 'Plataforma abierta',
	platformHeading: [
		'Modular por diseño.',
		'Sincronizado con conocimiento cero.',
	],
	platformIntro:
		'Tanto la aplicación de escritorio como el servidor de sincronización se publican bajo licencia MIT. Elige una pestaña abajo para ver cómo funcionan los plugins aislados, MCP bidireccional y la sincronización cifrada.',
	platformTabs: [
		{
			id: 'plugins',
			label: 'Plugins modulares',
			icon: PlugIcon,
			kicker: 'Plugins aislados',
			title: 'Ocho plugins integrados, más los que crees tú o el Chat',
			body: 'Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs vienen integrados hoy sobre el mismo límite de plugins aislados. Cada plugin guarda Markdown normal en tu carpeta. Esa misma arquitectura está pensada para sumar con el tiempo chat de equipo, llamadas y herramientas internas.',
			steps: [
				{
					title: 'Activar por carpeta',
					detail:
						'Abre Settings > Plugins para activar módulos en un espacio de equipo y mantenerlos apagados en notas personales. Ocultar un plugin deja intactos sus archivos Markdown.',
				},
				{
					title: 'Pedir al Chat que construya plugins nuevos',
					detail:
						'Describe cualquier herramienta o app que necesites, desde un temporizador Pomodoro hasta un registro interno. El Chat escribe, compila sin conexión sin herramientas de desarrollo y prepara un plugin aislado para tu aprobación.',
				},
				{
					title: 'Escribir o instalar plugins aislados',
					detail:
						'Quienes programan también pueden crear plugins en TypeScript o Rust, o instalar plugins de la comunidad desde una carpeta o GitHub tras revisar cada permiso.',
				},
			],
			part: 'plugins',
			link: { label: 'Leer la guía de plugins', target: 'pluginsDocs' },
		},
		{
			id: 'mcp',
			label: 'MCP bidireccional',
			icon: CodeIcon,
			kicker: 'Model Context Protocol',
			title: 'Conecta herramientas externas a Orbs, y agentes de código a tu carpeta',
			body: 'Noura habla MCP en ambos sentidos. El cliente saliente MCP en modo código permite que el Chat y los Orbs busquen y llamen herramientas externas bajo demanda sin llenar el contexto de esquemas; el servidor MCP integrado abre tu carpeta Markdown a agentes de programación externos.',
			steps: [
				{
					title: 'Cliente saliente MCP en modo código',
					detail:
						'El Chat y los Orbs descubren y llaman herramientas externas solo cuando la tarea las pide. El contexto se mantiene ligero y las credenciales siguen en el llavero del sistema.',
				},
				{
					title: 'Servidor MCP integrado',
					detail:
						'Copia una configuración local desde Settings para que Claude Desktop, Cursor o tus agentes lean y actualicen notas y tareas mediante los servicios compartidos.',
				},
				{
					title: 'Límites de confianza claros',
					detail:
						'Las llamadas salientes siguen las aprobaciones de Noura. Los clientes externos conectados al servidor MCP corren sin confirmación por llamada, así que conecta solo herramientas de confianza.',
				},
			],
			part: 'mcp',
		},
		{
			id: 'sync',
			label: 'Sincronización cifrada',
			icon: RefreshCwIcon,
			kicker: 'Cifrado de extremo a extremo',
			title: 'Sincroniza entre dispositivos y equipos, o aloja gratis',
			body: 'Los espacios locales no requieren cuenta. Activa la sincronización cifrada de conocimiento cero para mantener tus carpetas al día en macOS, Windows y Linux y compartir con hasta 20 miembros bajo un solo plan titular.',
			steps: [
				{
					title: 'Cifrado antes de subir',
					detail:
						'Tus dispositivos cifran cada archivo antes de salir del disco. Las claves permanecen en los dispositivos de los miembros y nunca llegan a nuestros servidores.',
				},
				{
					title: 'Un solo plan cubre a todo el equipo',
					detail:
						'Gratis cubre 1 espacio, 100 MB, dispositivos ilimitados y 4 miembros. Estándar ($4 USD/mes anual) cubre 1 GB y 20 miembros; Plus ($8 USD/mes anual) cubre 10 espacios y 10 GB (hasta 100 GB disponibles).',
				},
				{
					title: 'Autoalojamiento bajo licencia MIT',
					detail:
						'Ejecuta el servidor de sincronización de código abierto en tu propia máquina o servidor de empresa sin coste de licencia.',
				},
			],
			codeTitle: 'Servidor de sincronización autoalojado',
			code: `git clone https://github.com/lobbystack/noura.git
cd noura
cargo run -p sync-server -- --help`,
			link: { label: 'Comparar planes de sincronización', target: 'pricing' },
		},
	],
	copyLabel: 'Copiar',
	copiedLabel: 'Copiado',
	matrixKicker: 'Directorio de funciones',
	matrixHeading: ['Disponible hoy en Noura.', 'Abre cualquier página para explorarla.'],
	matrixGroups: [
		{
			heading: 'IA, Orbs y voz',
			items: [
				{
					name: 'Orbs',
					detail:
						'Agentes Markdown autónomos con horarios, vigilancia de archivos y aprobaciones firmadas.',
					slug: 'orbs',
				},
				{
					name: 'Chat interactivo',
					detail:
						'Comandos aislados, creación de plugins y más de 300 modelos, Ollama o ChatGPT.',
					slug: 'ai',
				},
				{
					name: 'Dictado local',
					detail: 'Voz a texto en el dispositivo dentro de Noura u otras apps.',
					slug: 'dictation',
				},
				{
					name: 'Transcripción de reuniones',
					detail: 'Captura de micrófono y audio del sistema con modelos locales.',
					slug: 'transcription',
				},
			],
		},
		{
			heading: 'Espacio compartido',
			items: [
				{
					name: 'Notas y docs',
					detail: 'Archivos Markdown planos que tu equipo y tus agentes editan directo.',
					slug: 'notes',
				},
				{
					name: 'Archivos y PDF',
					detail: 'Lee PDF e imágenes junto a tus notas con edición externa segura.',
					slug: 'files',
				},
				{
					name: 'Búsqueda de texto completo',
					detail: 'Consulta local instantánea en nombres de archivo, notas y tareas.',
					slug: 'search',
				},
			],
		},
		{
			heading: 'Planificación en equipo',
			items: [
				{
					name: 'Tareas',
					detail: 'Responsables, prioridades, fechas límite y enlaces a la nota de origen.',
					slug: 'tasks',
				},
				{
					name: 'Tableros de proyecto',
					detail: 'Sigue etapas y entregables sobre archivos Markdown enlazados.',
					slug: 'projects',
				},
				{
					name: 'Vistas de calendario',
					detail: 'Vistas de mes, semana y día con eventos y tareas pendientes.',
					slug: 'calendar',
				},
			],
		},
		{
			heading: 'Plataforma y sincronización',
			items: [
				{
					name: 'Plugins aislados',
					detail: 'Módulos con permisos verificados creados por el Chat, TypeScript o Rust.',
					slug: 'plugins',
				},
				{
					name: 'MCP bidireccional',
					detail: 'Cliente saliente en modo código y servidor integrado para agentes externos.',
					slug: 'mcp',
				},
				{
					name: 'Sincronización cifrada',
					detail: 'Conocimiento cero para hasta 20 miembros o autoalojamiento MIT.',
					slug: 'sync',
				},
			],
		},
	],
	faqKicker: 'Preguntas',
	faqHeading: 'Detalles antes de instalar.',
	faqs: [
		{
			question: '¿Noura funciona sin cuenta ni conexión a internet?',
			answer:
				'Sí. Instala la aplicación de escritorio en macOS, Windows o Linux y abre cualquier carpeta local. Solo necesitas cuenta si activas la sincronización cifrada alojada.',
		},
		{
			question: '¿Qué pasa con mis archivos si dejo de usar Noura?',
			answer:
				'Cada nota, tarea, proyecto, transcripción, historial de chat y memoria de Orb permanece en tu disco como Markdown normal en la carpeta elegida. Abre tu carpeta en cualquier editor o gestiónala con Git cuando quieras.',
		},
		{
			question: '¿Puedo desactivar el Chat, los Orbs, la voz o los tableros?',
			answer:
				'Sí. Abre Settings > Plugins y apaga cualquier plugin integrado por espacio. Al desactivarlo desaparece su interfaz y sus archivos Markdown siguen intactos en el disco.',
		},
		{
			question: '¿Noura puede crecer más allá de los ocho plugins integrados?',
			answer:
				'Sí. Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs vienen integrados hoy. Describe cualquier herramienta o app en el Chat para escribir, compilar sin conexión y preparar un plugin aislado para tu aprobación, instala plugins de la comunidad o escribe los tuyos en TypeScript o Rust. Ese mismo límite de plugins también está pensado para admitir futuros plugins de comunicación en equipo, como chat y llamadas, en la misma carpeta Markdown.',
		},
		{
			question: '¿Dónde se guardan mis claves API y cobra Noura créditos de IA?',
			answer:
				'Noura guarda las claves API en el llavero de tu sistema operativo y nunca las escribe en archivos del espacio, cachés ni copias de sincronización. Usas tus propias claves, un plan de ChatGPT Plus o Pro, o modelos locales de Ollama con cero recargo de créditos por parte de Noura.',
		},
	],
	ctaHeading: ['Lleva tu trabajo a una carpeta abierta.', 'Suma plugins al crecer.'],
	ctaBody:
		'Descarga Noura gratis bajo licencia MIT para macOS, Windows o Linux. Los espacios locales no necesitan cuenta.',
	ctaDownload: 'Descargar Noura',
	ctaSolutions: 'Explorar soluciones',
	ctaPricing: 'Ver precios',
};

export const productCopy: Record<Locale, ProductCopy> = { en, fr, es };
