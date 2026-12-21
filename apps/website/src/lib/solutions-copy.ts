/**
 * Copy for the Solutions hub page (EN, FR, and ES).
 * Every claim reflects shipped Noura features, roadmap boundaries, and sync plan limits.
 */
import type { Component } from 'svelte';
import type { PartName } from '$lib/components/AppPart.svelte';
import type { Locale } from '$lib/i18n';

import BookOpenIcon from '$lib/components/icons/book-open.svelte';
import BriefcaseIcon from '$lib/components/icons/briefcase.svelte';
import CodeIcon from '$lib/components/icons/code.svelte';
import OrbIcon from '$lib/components/icons/orb.svelte';
import StickyNoteIcon from '$lib/components/icons/sticky-note.svelte';
import TerminalIcon from '$lib/components/icons/terminal.svelte';

export type AudienceId =
	| 'small-business'
	| 'ai-agents'
	| 'developers'
	| 'solo'
	| 'students'
	| 'linux';

export interface AudienceTab {
	id: AudienceId;
	label: string;
	icon: Component;
	tagline: string;
	plugins: ReadonlyArray<string>;
	syncPlan: string;
	steps: ReadonlyArray<{ title: string; detail: string }>;
	ctaLabel: string;
	ctaTarget: 'download' | 'pricing' | 'product' | 'selfHosting';
}

export interface FeaturedSolution {
	id: 'small-business' | 'ai-agents';
	badge: string;
	kicker: string;
	heading: [string, string];
	lead: string;
	cards: ReadonlyArray<{ title: string; body: string }>;
	setupNote: string;
	plugins: ReadonlyArray<string>;
	ctaLabel: string;
	ctaTarget: 'download' | 'pricing' | 'product';
	screen: 'files' | 'tasks' | 'ai';
	alt: string;
}

export interface SecondarySolution {
	id: 'developers' | 'solo' | 'students' | 'linux';
	kicker: string;
	title: string;
	lead: string;
	points: ReadonlyArray<string>;
	chips: ReadonlyArray<string>;
	part: PartName;
	ctaLabel: string;
	ctaTarget: 'download' | 'product' | 'selfHosting';
}

export interface SolutionsCopy {
	title: string;
	description: string;
	eyebrow: string;
	heading: [string, string];
	intro: string;
	primaryCta: string;
	secondaryCta: string;
	smallBusiness: FeaturedSolution;
	aiAgents: FeaturedSolution;
	moreLead: [string, string];
	secondary: ReadonlyArray<SecondarySolution>;
	plannerKicker: string;
	plannerHeading: [string, string];
	plannerIntro: string;
	plannerPluginsLabel: string;
	plannerSyncLabel: string;
	audiences: ReadonlyArray<AudienceTab>;
	privacyId: string;
	privacyKicker: string;
	privacyHeading: [string, string];
	privacyStats: ReadonlyArray<{ value: string; label: string; detail: string }>;
	privacyTall: {
		badge: string;
		value: string;
		label: string;
		body: string;
	};
	privacyMoreHeading: string;
	privacyChecks: ReadonlyArray<string>;
	faqKicker: string;
	faqHeading: string;
	faqs: ReadonlyArray<{ question: string; answer: string }>;
	ctaHeading: [string, string];
	ctaBody: string;
	ctaDownload: string;
	ctaProduct: string;
	ctaPricing: string;
}

const en: SolutionsCopy = {
	title: 'Workspace Solutions for Teams, AI Agents & Builders · Noura',
	description:
		'Run your company, autonomous Orbs, code docs, research archive, or semester from one open Markdown folder you own forever under the MIT license.',
	eyebrow: 'Solutions',
	heading: ['One shared brain.', 'Shaped for each folder.'],
	intro:
		'Put your team knowledge, tasks, projects, schedules, call transcripts, and long-running AI agents in one MIT-licensed Markdown folder you own. Enable built-in plugins per folder today, or ask Chat to build a custom sandboxed plugin offline when your workflow needs one.',
	primaryCta: 'Download Noura',
	secondaryCta: 'Explore product features',
	smallBusiness: {
		id: 'small-business',
		badge: 'Up to 20 members · From $4/mo',
		kicker: 'Small businesses & teams',
		heading: ['Run your company from one', 'shared brain you own.'],
		lead: 'Closed cloud tools lock company briefs, task trackers, and agent memory inside proprietary databases with rising per-seat bills. Noura keeps your entire operation in one open Markdown folder that both your team and your AI agents work in directly. Share end-to-end encrypted sync with up to 20 members under one owner plan from $4 a month billed yearly, or self-host the MIT sync server.',
		cards: [
			{
				title: 'Agents that act across your company folder',
				body: 'Because docs, meeting notes, tasks, projects, and transcripts are plain Markdown in one directory, Chat and Orbs create and assign tasks, update project briefs, and keep inspectable Markdown memory.',
			},
			{
				title: 'One modular app built to grow with your team',
				body: 'Start with built-in Tasks, Projects, Calendar, Voice, Chat, and Orbs. Ask Chat to build custom internal plugins offline, on a boundary designed to expand toward future team communication plugins on the same open folder.',
			},
			{
				title: 'Predictable pricing for up to 20 members',
				body: 'Standard ($4/mo yearly, 1 GB) and Plus ($8/mo yearly, 10 workspaces, 10 to 100 GB) let one owner invite up to 20 members, and invited teammates join free. Or self-host the MIT sync server at $0.',
			},
			{
				title: 'Zero-knowledge encrypted sync',
				body: 'Each teammate’s computer encrypts client files before upload. Hosted servers hold encrypted data only and never read your workspace.',
			},
		],
		setupNote:
			'Recommended: Standard ($4/mo yearly) or Plus ($8/mo yearly, up to 10 workspaces)',
		plugins: ['Projects', 'Tasks', 'Calendar', 'Chat', 'Orbs', 'Transcription'],
		ctaLabel: 'Compare team sync plans',
		ctaTarget: 'pricing',
		screen: 'tasks',
		alt: 'Team project tasks grouped by due date in Noura alongside task details',
	},
	aiAgents: {
		id: 'ai-agents',
		badge: 'Free with your keys or Ollama',
		kicker: 'Long-running AI agents',
		heading: ['Delegate recurring work', 'to sandboxed Orbs.'],
		lead: 'Cloud agent suites run your business context inside vendor-managed servers and charge metered credit fees on every run. Noura runs proactive Orbs directly on your local Markdown folder inside an OS sandbox, pauses behind device-signed approval gates before risky actions, and charges zero AI credit markup.',
		cards: [
			{
				title: 'Schedules, file watchers, and Markdown memory',
				body: 'Define an Orb in a Markdown file to send morning briefings, turn finished call transcripts into tasks, or watch client folders. Its persistent memory stays readable right inside your workspace.',
			},
			{
				title: 'Connect external tools via Code Mode MCP',
				body: 'Outbound Code Mode MCP lets Chat and Orbs discover and call external work tools on demand instead of dumping giant tool definitions into every prompt.',
			},
			{
				title: 'OS sandbox and device-signed approvals',
				body: 'Orbs execute shell commands inside an OS sandbox with taint tracking. Destructive edits, out-of-scope writes, or new external calls wait for your approval on desktop or mobile.',
			},
			{
				title: 'Bring any model, zero credit tax',
				body: 'Use API keys for 300+ providers kept in your OS keychain, sign in with ChatGPT Plus or Pro, or run Ollama locally offline. Noura adds zero markup on tokens.',
			},
		],
		setupNote: 'Included free in the MIT desktop app with your own keys or Ollama',
		plugins: ['Orbs', 'Chat', 'Tasks', 'Projects', 'Calendar'],
		ctaLabel: 'Download Noura free',
		ctaTarget: 'download',
		screen: 'ai',
		alt: 'Noura AI workspace showing an agent creating tasks and updating files in a local folder',
	},
	moreLead: [
		'Built for builders, researchers, and students too.',
		'The same open Markdown folder adapts to code, long-term writing, classes, and Linux.',
	],
	secondary: [
		{
			id: 'developers',
			kicker: 'Developers & AI builders',
			title: 'Git-friendly folders, two-way MCP, and WebAssembly plugins',
			lead: 'Edit specs and tasks in Neovim, VS Code, or scripts while Noura watches disk updates. Connect external coding agents through the built-in MCP server, give Chat and Orbs outbound Code Mode MCP, and build sandboxed plugins in Rust, TypeScript, or directly inside Chat.',
			points: [
				'The desktop app, plugins, and built-in MCP server share the same Rust core.',
				'Author sandboxed WebAssembly plugins in Rust or TypeScript, or prototype one offline in Chat.',
				'Self-host the MIT sync server on your own machine or cloud infrastructure.',
			],
			chips: ['Two-way MCP', 'WebAssembly', 'Rust / TypeScript', 'MIT'],
			part: 'mcp',
			ctaLabel: 'Read self-hosting guide',
			ctaTarget: 'selfHosting',
		},
		{
			id: 'solo',
			kicker: 'Solo founders & researchers',
			title: 'An open personal second brain that outlives any app',
			lead: 'Keep papers, drafts, reference PDFs, and daily plans in one plain Markdown folder you back up with Time Machine, rsync, or Git. Dictate offline and let personal Orbs handle morning briefings and triage on your own files.',
			points: [
				'Ask Chat or scheduled Orbs to extract tasks, draft summaries, and store plain Markdown memory.',
				'Dictate offline with on-device speech models into Noura or paste directly into other writing apps.',
				'Stay 100% offline with no account, or add Free or Standard encrypted sync across your computers.',
			],
			chips: ['Dictation', 'PDF tabs', 'Orbs', 'Ollama'],
			part: 'calendar-day',
			ctaLabel: 'Explore product features',
			ctaTarget: 'product',
		},
		{
			id: 'students',
			kicker: 'Students & group projects',
			title: 'Offline course notes, syllabus PDFs, and free 4-person sync',
			lead: 'Keep every lecture note, syllabus PDF, and exam deadline in one offline folder on macOS, Windows, or Linux for $0. Turn on Free encrypted sync for 4-person group projects and keep every file after graduation.',
			points: [
				'Open reading PDFs and lecture slides in tabs right beside your Markdown notes.',
				'Enter exam and lab deadlines once so they appear in both Tasks and Calendar.',
				'Transcribe study sessions locally on your laptop without uploading audio to a third-party cloud.',
			],
			chips: ['Free app', '4-member sync', 'Offline', 'Local voice'],
			part: 'task-rows',
			ctaLabel: 'Download free for your laptop',
			ctaTarget: 'download',
		},
		{
			id: 'linux',
			kicker: 'Linux users',
			title: 'Fast native Rust workspace with plain Markdown folders',
			lead: 'Run a lightweight native Rust app on Linux with plain directories that work beside Neovim, Helix, VS Code, and Git. Turn on built-in Tasks, Projects, Calendar, Chat, and Orbs free, and sync across Linux, macOS, and Windows.',
			points: [
				'Compiled natively in Rust for instant startup and lower memory usage than web-wrapped desktop apps.',
				'Delete the local search cache anytime and Noura rebuilds the same state from your files on disk.',
				'Sync unlimited devices on Free encrypted sync or run the MIT sync server on your own Linux box.',
			],
			chips: ['Rust native', 'Tasks & Calendar', 'MIT', 'Self-hostable'],
			part: 'file-tree',
			ctaLabel: 'Download for Linux',
			ctaTarget: 'download',
		},
	],
	plannerKicker: 'Workspace blueprint',
	plannerHeading: ['Match a setup', 'to your week.'],
	plannerIntro:
		'Select a profile to see which plugins to switch on, which sync option fits, and how to set up your first folder.',
	plannerPluginsLabel: 'Plugins to turn on',
	plannerSyncLabel: 'Sync option',
	audiences: [
		{
			id: 'small-business',
			label: 'Small businesses',
			icon: BriefcaseIcon,
			tagline: 'One open company brain for up to 20 members with encrypted sync.',
			plugins: ['Projects', 'Tasks', 'Calendar', 'Chat', 'Orbs', 'Transcription'],
			syncPlan:
				'Standard ($4/mo yearly, 1 GB, 20 members) or Plus ($8/mo yearly, 10 workspaces, 10 to 100 GB)',
			steps: [
				{
					title: 'Set up company or client workspaces',
					detail:
						'Run one shared workspace on Standard or separate up to 10 client spaces on Plus.',
				},
				{
					title: 'Connect your team’s approved AI provider',
					detail:
						'Store API keys in each OS keychain and schedule a weekday Orb for briefings and overdue checks.',
				},
				{
					title: 'Turn on encrypted sync',
					detail:
						'Invite up to 20 teammates (joining is free), or self-host the MIT sync server on company hardware.',
				},
			],
			ctaLabel: 'Compare sync plans',
			ctaTarget: 'pricing',
		},
		{
			id: 'ai-agents',
			label: 'AI agents',
			icon: OrbIcon,
			tagline: 'Long-running sandboxed Orbs on plain Markdown with zero credit tax.',
			plugins: ['Orbs', 'Chat', 'Tasks', 'Projects', 'Calendar'],
			syncPlan: 'Free locally with your keys or Ollama, or any hosted / self-hosted sync plan',
			steps: [
				{
					title: 'Write an Orb file in your folder',
					detail:
						'Set the schedule or file watcher trigger, instructions, and allowed tools in plain Markdown.',
				},
				{
					title: 'Add your model and outbound MCP tools',
					detail:
						'Connect an API key in your OS keychain or Ollama locally, plus any external tools over Code Mode MCP.',
				},
				{
					title: 'Approve sensitive actions on your device',
					detail:
						'Let Orbs run commands in an OS sandbox and review device-signed approval prompts from desktop or mobile.',
				},
			],
			ctaLabel: 'Download Noura free',
			ctaTarget: 'download',
		},
		{
			id: 'developers',
			label: 'Developers & AI',
			icon: CodeIcon,
			tagline: 'Git-friendly Markdown, two-way MCP, and sandboxed WebAssembly plugins.',
			plugins: ['Chat', 'Orbs', 'Tasks', 'Projects', 'Custom plugins'],
			syncPlan: 'Git, Plus sync, or self-hosted MIT sync server',
			steps: [
				{
					title: 'Keep specs and tasks in Markdown',
					detail:
						'Edit files in your code editor while Noura watches disk updates and surfaces conflicts cleanly.',
				},
				{
					title: 'Wire up two-way MCP',
					detail:
						'Connect external coding agents to Noura’s built-in MCP server, and give Chat and Orbs outbound Code Mode MCP.',
				},
				{
					title: 'Build a custom plugin',
					detail:
						'Author a WebAssembly plugin in Rust or TypeScript, or ask Chat to compile and stage one offline.',
				},
			],
			ctaLabel: 'Read self-hosting guide',
			ctaTarget: 'selfHosting',
		},
		{
			id: 'solo',
			label: 'Solo & research',
			icon: StickyNoteIcon,
			tagline: 'Long-lived Markdown second brain with local voice and personal Orbs.',
			plugins: ['Tasks', 'Calendar', 'Dictation', 'Chat', 'Orbs'],
			syncPlan: 'Offline (no account) or Free / Standard sync across your devices',
			steps: [
				{
					title: 'Point Noura at your notes folder',
					detail:
						'Keep PDFs, images, and Markdown notes together so local search covers every draft and quote.',
				},
				{
					title: 'Download an on-device speech model',
					detail:
						'Dictate ideas offline into Noura or paste recognized speech directly into your writing apps.',
				},
				{
					title: 'Add Ollama or your own API key',
					detail:
						'Run a personal morning Orb on your own hardware or through your chosen cloud provider.',
				},
			],
			ctaLabel: 'Explore product features',
			ctaTarget: 'product',
		},
		{
			id: 'students',
			label: 'Students',
			icon: BookOpenIcon,
			tagline: 'One offline folder per semester, $0 app and free 4-member sync.',
			plugins: ['Tasks', 'Calendar', 'Transcription', 'Chat (optional)'],
			syncPlan: 'Free sync: 1 workspace, 100 MB, up to 4 members',
			steps: [
				{
					title: 'Create a semester folder',
					detail:
						'Add one subfolder per course for Markdown lecture notes and syllabus PDFs.',
				},
				{
					title: 'Enable Tasks and Calendar',
					detail:
						'Enter exam dates and assignments once so they appear in both Tasks and Calendar.',
				},
				{
					title: 'Share group workspaces free',
					detail:
						'Invite up to 3 classmates on Free sync when a group project starts.',
				},
			],
			ctaLabel: 'Download Noura free',
			ctaTarget: 'download',
		},
		{
			id: 'linux',
			label: 'Linux users',
			icon: TerminalIcon,
			tagline:
				'MIT open-source notes, tasks, calendar, and agents written natively in Rust.',
			plugins: ['Tasks', 'Projects', 'Calendar', 'Chat', 'Orbs'],
			syncPlan:
				'Free E2EE sync (100 MB, unlimited devices) or self-hosted MIT sync server',
			steps: [
				{
					title: 'Point Noura at any local folder',
					detail:
						'Keep your Markdown notes and project files in plain directories compatible with Neovim, Helix, and Git.',
				},
				{
					title: 'Turn on built-in plugins free',
					detail:
						'Run native Tasks, Projects, Calendar, Chat, and Orbs on Linux with zero paid add-ons.',
				},
				{
					title: 'Sync across Linux, macOS, and Windows',
					detail:
						'Connect unlimited devices with Free hosted E2EE sync or run the MIT sync server on your own machine.',
				},
			],
			ctaLabel: 'Download Noura free',
			ctaTarget: 'download',
		},
	],
	privacyId: 'privacy',
	privacyKicker: 'Ownership by design',
	privacyHeading: ['Your files stay yours.', 'On every plan.'],
	privacyStats: [
		{
			value: '0',
			label: 'Analytics or crash trackers in the app',
			detail:
				'The desktop app sends no telemetry or crash reports. The website counts visits without cookies.',
		},
		{
			value: '100%',
			label: 'Plain Markdown files on your disk',
			detail:
				'Your folder holds the real files. Back it up, version it, or open it in another app at any time.',
		},
	],
	privacyTall: {
		badge: 'End-to-end encrypted',
		value: 'MIT',
		label: 'Open-source app and sync server',
		body: 'Hosted sync encrypts every file on member devices before upload. The server stores only encrypted data and cannot read your workspace. Inspect the source code on GitHub or run the sync server on your own machine.',
	},
	privacyMoreHeading: 'Included in every workspace',
	privacyChecks: [
		'Offline-first on macOS, Windows, and Linux',
		'OS keychain storage for AI provider keys',
		'Device-signed approvals and OS sandboxing for Orbs',
		'Explicit permissions checked before any plugin touches your files',
		'Stable object IDs that survive moves and renames',
		'Zero account requirement for local workspaces',
	],
	faqKicker: 'Questions',
	faqHeading: 'Common questions from teams and builders.',
	faqs: [
		{
			question: 'How does pricing work for a small team of 8 or 15 people?',
			answer:
				'The workspace owner picks Standard ($4/mo billed yearly, 1 workspace, 1 GB) or Plus ($8/mo billed yearly, 10 workspaces, 10 GB), and invites up to 20 members. Joining someone else’s workspace is free and counts against the owner’s storage. You can also self-host the MIT sync server at $0 license cost.',
		},
		{
			question: 'Does Noura charge metered AI credits to run Orbs or Chat?',
			answer:
				'No. Chat and Orbs are included free in the MIT desktop app. Connect your own API keys for 300+ providers, sign in with ChatGPT Plus or Pro, or run Ollama locally offline with zero token markup from Noura.',
		},
		{
			question:
				'Can a company separate workspaces by client or department?',
			answer:
				'Yes. On Plus you can sync up to 10 separate workspaces with different members and plugins enabled in each one (with an optional 100 GB upgrade). Local workspaces have no count limit.',
		},
		{
			question: 'Is there a student discount, or is Noura already free?',
			answer:
				'The desktop app is free for students and everyone else. Free sync also covers 1 workspace, 100 MB, unlimited devices, and up to 4 members for group projects at $0.',
		},
	],
	ctaHeading: ['Start with one open folder.', 'Scale with your team and agents.'],
	ctaBody:
		'Download the desktop app for macOS, Windows, or Linux. Switch on the plugins that fit your work.',
	ctaDownload: 'Download Noura',
	ctaProduct: 'Explore product',
	ctaPricing: 'View pricing',
};

const fr: SolutionsCopy = {
	title: 'Solutions pour équipes, agents IA et bâtisseurs · Noura',
	description:
		'Pilotez votre entreprise, vos Orbs autonomes, votre documentation technique, vos recherches ou vos études depuis un dossier Markdown ouvert sous licence MIT.',
	eyebrow: 'Solutions',
	heading: ['Un cerveau partagé.', 'Façonné pour chaque dossier.'],
	intro:
		'Réunissez le savoir de votre équipe, vos tâches, projets, horaires, transcriptions et agents IA autonomes dans un seul dossier Markdown sous licence MIT qui vous appartient. Activez les extensions intégrées par dossier aujourd’hui, ou demandez au Chat de bâtir hors ligne une extension isolée sur mesure.',
	primaryCta: 'Télécharger Noura',
	secondaryCta: 'Voir les fonctionnalités',
	smallBusiness: {
		id: 'small-business',
		badge: 'Jusqu’à 20 membres · Dès 4\u00a0$\u00a0US/mois',
		kicker: 'Petites entreprises et équipes',
		heading: [
			'Pilotez votre entreprise depuis un',
			'cerveau partagé qui vous appartient.',
		],
		lead: 'Les suites fermées enferment vos cahiers clients, suivis de tâches et mémoires d’agents dans des bases propriétaires facturées par siège. Noura réunit toute votre exploitation dans un dossier Markdown ouvert où votre équipe et vos agents IA travaillent ensemble. Synchronisez de bout en bout jusqu’à 20 personnes sous un seul forfait propriétaire dès 4\u00a0$\u00a0US par mois (facturation annuelle), ou auto-hébergez le serveur MIT.',
		cards: [
			{
				title: 'Des agents qui agissent sur votre dossier d’entreprise',
				body: 'Comme vos documents, comptes rendus, tâches, projets et transcriptions sont en Markdown dans un même dossier, le Chat et les Orbs créent et assignent des tâches, mettent à jour les projets et gardent une mémoire Markdown lisible.',
			},
			{
				title: 'Une application modulaire qui grandit avec l’équipe',
				body: 'Démarrez avec Tâches, Projets, Calendrier, Voix, Chat et Orbs. Demandez au Chat de bâtir des extensions internes hors ligne, sur une base conçue pour accueillir à terme des extensions de communication d’équipe dans le même dossier.',
			},
			{
				title: 'Un tarif prévisible jusqu’à 20 membres',
				body: 'Standard (4\u00a0$\u00a0US/mois annuel, 1\u00a0Go) et Plus (8\u00a0$\u00a0US/mois annuel, 10 espaces, 10 à 100\u00a0Go) permettent au propriétaire d’inviter jusqu’à 20 membres gratuitement. Ou auto-hébergez le serveur MIT à 0\u00a0$.',
			},
			{
				title: 'Synchronisation chiffrée à connaissance nulle',
				body: 'Chaque ordinateur chiffre les fichiers clients avant l’envoi. Les serveurs hébergés ne conservent que des données chiffrées et ne lisent jamais votre espace.',
			},
		],
		setupNote:
			'Conseillé\u00a0: Standard (4\u00a0$\u00a0US/mois annuel) ou Plus (8\u00a0$\u00a0US/mois annuel, jusqu’à 10 espaces)',
		plugins: ['Projets', 'Tâches', 'Calendrier', 'Chat', 'Orbs', 'Transcription'],
		ctaLabel: 'Comparer les forfaits d’équipe',
		ctaTarget: 'pricing',
		screen: 'tasks',
		alt: 'Tâches de projet d’équipe groupées par date d’échéance dans Noura avec panneau de détail',
	},
	aiAgents: {
		id: 'ai-agents',
		badge: 'Gratuit avec vos clés ou Ollama',
		kicker: 'Agents IA autonomes',
		heading: ['Déléguez le travail récurrent', 'à des Orbs isolés.'],
		lead: 'Les plateformes d’agents infonuagiques hébergent le contexte de votre entreprise sur des serveurs tiers et facturent des crédits à chaque exécution. Noura fait tourner des Orbs proactifs directement sur votre dossier Markdown dans un bac à sable système, pause devant une approbation signée avant tout geste risqué et n’ajoute aucune taxe en crédits IA.',
		cards: [
			{
				title: 'Horaires, surveillance de fichiers et mémoire Markdown',
				body: 'Décrivez un Orb dans un fichier Markdown pour préparer un bilan matinal, convertir une transcription d’appel en tâches ou surveiller un dossier client. Sa mémoire persistante reste lisible dans votre espace.',
			},
			{
				title: 'Outils externes à la demande via Code Mode MCP',
				body: 'Le mode sortant Code Mode MCP permet au Chat et aux Orbs de découvrir et d’appeler vos outils externes seulement au besoin, sans gonfler chaque requête de schémas géants.',
			},
			{
				title: 'Bac à sable système et approbations signées',
				body: 'Les Orbs exécutent leurs commandes dans un bac à sable système avec suivi de contamination. Toute suppression, écriture hors périmètre ou connexion externe nouvelle attend votre feu vert sur ordinateur ou téléphone.',
			},
			{
				title: 'Vos propres modèles, zéro marge sur les jetons',
				body: 'Branchez vos clés pour plus de 300 fournisseurs gardées dans le trousseau du système, connectez ChatGPT Plus ou Pro, ou lancez Ollama hors ligne. Noura ne vend aucun forfait de crédits IA.',
			},
		],
		setupNote:
			'Inclus gratuitement dans l’application MIT avec vos clés API ou Ollama',
		plugins: ['Orbs', 'Chat', 'Tâches', 'Projets', 'Calendrier'],
		ctaLabel: 'Télécharger Noura gratuitement',
		ctaTarget: 'download',
		screen: 'ai',
		alt: 'Espace IA de Noura montrant un agent créant des tâches et mettant à jour les fichiers d’un dossier local',
	},
	moreLead: [
		'Conçu aussi pour les bâtisseurs, les chercheurs et les étudiants.',
		'Le même dossier Markdown ouvert s’adapte au code, à la recherche, aux études et à Linux.',
	],
	secondary: [
		{
			id: 'developers',
			kicker: 'Développeurs et bâtisseurs IA',
			title: 'Dossiers prêts pour Git, MCP bidirectionnel et extensions WebAssembly',
			lead: 'Éditez spécifications et tâches dans Neovim, VS Code ou des scripts pendant que Noura surveille le disque. Reliez vos agents de code au serveur MCP intégré, ouvrez vos outils externes via Code Mode MCP et bâtissez des extensions isolées en Rust, en TypeScript ou directement dans le Chat.',
			points: [
				'L’application de bureau, les extensions et le serveur MCP intégré partagent le même noyau Rust.',
				'Écrivez des extensions WebAssembly en Rust ou TypeScript, ou compilez-en une hors ligne dans le Chat.',
				'Auto-hébergez le serveur de synchronisation MIT sur votre propre infrastructure.',
			],
			chips: ['MCP bidirectionnel', 'WebAssembly', 'Rust / TypeScript', 'MIT'],
			part: 'mcp',
			ctaLabel: 'Lire le guide d’auto-hébergement',
			ctaTarget: 'selfHosting',
		},
		{
			id: 'solo',
			kicker: 'Fondateurs solo et recherche',
			title: 'Un second cerveau personnel qui survit à toute application',
			lead: 'Gardez articles, brouillons, PDF de référence et agenda dans un dossier Markdown que vous sauvegardez avec Time Machine, rsync ou Git. Dictez hors ligne et laissez des Orbs personnels gérer vos bilans matinaux et votre triage.',
			points: [
				'Demandez au Chat ou à des Orbs planifiés de créer des tâches, résumer des textes et garder une mémoire Markdown.',
				'Dictez hors ligne avec des modèles vocaux locaux dans Noura ou collez le texte dans vos logiciels d’écriture.',
				'Restez 100\u00a0% hors ligne sans compte, ou ajoutez la synchro chiffrée Gratuite ou Standard entre vos ordinateurs.',
			],
			chips: ['Dictée', 'Onglets PDF', 'Orbs', 'Ollama'],
			part: 'calendar-day',
			ctaLabel: 'Voir les fonctionnalités',
			ctaTarget: 'product',
		},
		{
			id: 'students',
			kicker: 'Étudiants et travaux d’équipe',
			title: 'Notes de cours hors ligne, PDF et synchro gratuite à 4',
			lead: 'Gardez chaque note de cours, PDF de syllabus et date d’examen dans un dossier hors ligne sur macOS, Windows ou Linux pour 0\u00a0$. Activez la synchro chiffrée Gratuite pour vos travaux à 4 et conservez vos fichiers après le diplôme.',
			points: [
				'Ouvrez vos PDF de lecture et diapositives dans un onglet juste à côté de vos notes Markdown.',
				'Saisissez examens et remises une fois pour les voir dans Tâches et dans le Calendrier.',
				'Transcrivez vos séances d’étude localement sur votre portable sans envoyer l’audio vers un nuage tiers.',
			],
			chips: ['App gratuite', 'Synchro à 4', 'Hors ligne', 'Voix locale'],
			part: 'task-rows',
			ctaLabel: 'Télécharger gratuitement',
			ctaTarget: 'download',
		},
		{
			id: 'linux',
			kicker: 'Utilisateurs Linux',
			title: 'Espace natif en Rust sur de simples dossiers Markdown',
			lead: 'Profitez d’une application Rust légère sur Linux avec des répertoires ouverts qui travaillent avec Neovim, Helix, VS Code et Git. Activez Tâches, Projets, Calendrier, Chat et Orbs gratuitement, et synchronisez Linux, macOS et Windows.',
			points: [
				'Compilé nativement en Rust pour démarrer vite en consommant bien moins de mémoire que les apps web emballées.',
				'Supprimez le cache de recherche local en tout temps\u00a0: Noura reconstruit le même état depuis vos fichiers.',
				'Synchronisez des appareils illimités sur le forfait Gratuit chiffré ou hébergez le serveur MIT sur votre machine Linux.',
			],
			chips: ['Rust natif', 'Tâches et Calendrier', 'MIT', 'Auto-hébergeable'],
			part: 'file-tree',
			ctaLabel: 'Télécharger pour Linux',
			ctaTarget: 'download',
		},
	],
	plannerKicker: 'Plan de configuration',
	plannerHeading: ['Adaptez la configuration', 'à votre semaine.'],
	plannerIntro:
		'Choisissez un profil pour voir quelles extensions activer, quelle option de synchronisation convient et comment structurer votre premier dossier.',
	plannerPluginsLabel: 'Extensions à activer',
	plannerSyncLabel: 'Option de synchronisation',
	audiences: [
		{
			id: 'small-business',
			label: 'Petites entreprises',
			icon: BriefcaseIcon,
			tagline: 'Un cerveau d’entreprise ouvert jusqu’à 20 membres avec synchro chiffrée.',
			plugins: [
				'Projets',
				'Tâches',
				'Calendrier',
				'Chat',
				'Orbs',
				'Transcription',
			],
			syncPlan:
				'Standard (4\u00a0$\u00a0US/mois annuel, 1\u00a0Go, 20 membres) ou Plus (8\u00a0$\u00a0US/mois annuel, 10 espaces, 10 à 100\u00a0Go)',
			steps: [
				{
					title: 'Structurer vos espaces clients ou internes',
					detail:
						'Utilisez un espace commun sur Standard ou séparez jusqu’à 10 dossiers clients sur Plus.',
				},
				{
					title: 'Brancher le fournisseur d’IA retenu',
					detail:
						'Gardez les clés dans le trousseau du système et planifiez un Orb matinal pour les suivis.',
				},
				{
					title: 'Activer la synchro chiffrée',
					detail:
						'Invitez jusqu’à 20 coéquipiers (l’accès invité est gratuit) ou hébergez le serveur MIT à l’interne.',
				},
			],
			ctaLabel: 'Comparer les forfaits',
			ctaTarget: 'pricing',
		},
		{
			id: 'ai-agents',
			label: 'Agents IA',
			icon: OrbIcon,
			tagline: 'Orbs autonomes en bac à sable sur Markdown, sans taxe en crédits.',
			plugins: ['Orbs', 'Chat', 'Tâches', 'Projets', 'Calendrier'],
			syncPlan:
				'Gratuit en local avec vos clés ou Ollama, ou avec tout forfait hébergé / auto-hébergé',
			steps: [
				{
					title: 'Décrire un Orb dans un fichier Markdown',
					detail:
						'Indiquez l’horaire ou le dossier surveillé, les consignes et les outils permis dans votre espace.',
				},
				{
					title: 'Ajouter votre modèle et vos outils MCP',
					detail:
						'Enregistrez votre clé API dans le trousseau ou branchez Ollama, puis ajoutez vos outils externes via Code Mode MCP.',
				},
				{
					title: 'Approuver les étapes sensibles sur votre appareil',
					detail:
						'Laissez l’Orb travailler en bac à sable système et validez ses demandes signées depuis votre poste ou votre téléphone.',
				},
			],
			ctaLabel: 'Télécharger Noura gratuitement',
			ctaTarget: 'download',
		},
		{
			id: 'developers',
			label: 'Développeurs et IA',
			icon: CodeIcon,
			tagline: 'Markdown prêt pour Git, MCP bidirectionnel et extensions WebAssembly.',
			plugins: ['Chat', 'Orbs', 'Tâches', 'Projets', 'Extensions sur mesure'],
			syncPlan: 'Git, synchro Plus ou serveur MIT auto-hébergé',
			steps: [
				{
					title: 'Garder spécifications et tâches en Markdown',
					detail:
						'Éditez les fichiers dans votre éditeur de code pendant que Noura recharge le disque et signale les conflits.',
				},
				{
					title: 'Activer MCP dans les deux sens',
					detail:
						'Connectez vos agents de code au serveur MCP intégré et ouvrez vos outils externes au Chat et aux Orbs via Code Mode MCP.',
				},
				{
					title: 'Bâtir une extension sur mesure',
					detail:
						'Écrivez une extension WebAssembly en Rust ou TypeScript, ou demandez au Chat d’en compiler une hors ligne.',
				},
			],
			ctaLabel: 'Lire le guide d’auto-hébergement',
			ctaTarget: 'selfHosting',
		},
		{
			id: 'solo',
			label: 'Autonomes et recherche',
			icon: StickyNoteIcon,
			tagline: 'Second cerveau Markdown durable avec voix locale et Orbs personnels.',
			plugins: ['Tâches', 'Calendrier', 'Dictée', 'Chat', 'Orbs'],
			syncPlan: 'Hors ligne (sans compte) ou synchro Gratuite / Standard',
			steps: [
				{
					title: 'Ouvrir votre dossier de notes',
					detail:
						'Gardez PDF, images et notes Markdown ensemble pour chercher dans chaque brouillon et citation.',
				},
				{
					title: 'Télécharger un modèle vocal local',
					detail:
						'Dictez hors ligne dans Noura ou collez le texte dans vos logiciels d’écriture.',
				},
				{
					title: 'Ajouter Ollama ou une clé API',
					detail:
						'Lancez un Orb matinal personnel sur votre machine ou avec votre fournisseur infonuagique.',
				},
			],
			ctaLabel: 'Voir les fonctionnalités',
			ctaTarget: 'product',
		},
		{
			id: 'students',
			label: 'Étudiants',
			icon: BookOpenIcon,
			tagline: 'Un dossier hors ligne par session, application et synchro à 4 gratuites.',
			plugins: ['Tâches', 'Calendrier', 'Transcription', 'Chat (facultatif)'],
			syncPlan: 'Synchro Gratuite\u00a0: 1 espace, 100\u00a0Mo, jusqu’à 4 membres',
			steps: [
				{
					title: 'Créer un dossier de session',
					detail:
						'Ajoutez un sous-dossier par cours pour vos notes Markdown et vos PDF.',
				},
				{
					title: 'Activer Tâches et Calendrier',
					detail:
						'Saisissez examens et remises une fois pour les voir dans les deux vues.',
				},
				{
					title: 'Partager vos travaux d’équipe',
					detail:
						'Invitez jusqu’à 3 coéquipiers sur le forfait Gratuit dès qu’un travail démarre.',
				},
			],
			ctaLabel: 'Télécharger Noura gratuitement',
			ctaTarget: 'download',
		},
		{
			id: 'linux',
			label: 'Utilisateurs Linux',
			icon: TerminalIcon,
			tagline:
				'Notes, tâches, calendrier et agents libres sous licence MIT écrits en Rust.',
			plugins: ['Tâches', 'Projets', 'Calendrier', 'Chat', 'Orbs'],
			syncPlan:
				'Synchro Gratuite E2EE (100\u00a0Mo, appareils illimités) ou serveur MIT auto-hébergé',
			steps: [
				{
					title: 'Ouvrir un dossier local',
					detail:
						'Gardez vos notes Markdown et projets dans des répertoires compatibles avec Neovim, Helix et Git.',
				},
				{
					title: 'Activer les extensions intégrées gratuitement',
					detail:
						'Utilisez Tâches, Projets, Calendrier, Chat et Orbs directement sur Linux sans module payant.',
				},
				{
					title: 'Synchroniser Linux, macOS et Windows',
					detail:
						'Reliez vos postes avec la synchro Gratuite chiffrée ou hébergez le serveur MIT sur votre machine.',
				},
			],
			ctaLabel: 'Télécharger Noura gratuitement',
			ctaTarget: 'download',
		},
	],
	privacyId: 'privacy',
	privacyKicker: 'Conçu pour la propriété',
	privacyHeading: ['Vos fichiers restent à vous.', 'Sur chaque forfait.'],
	privacyStats: [
		{
			value: '0',
			label: 'Pistage ou télémétrie dans l’application',
			detail:
				'L’application n’envoie ni analytique ni rapport de plantage. Le site compte les visites sans témoins.',
		},
		{
			value: '100\u00a0%',
			label: 'Fichiers Markdown simples sur votre disque',
			detail:
				'Votre dossier contient les vrais fichiers. Sauvegardez-le, versionnez-le ou ouvrez-le ailleurs en tout temps.',
		},
	],
	privacyTall: {
		badge: 'Chiffrement de bout en bout',
		value: 'MIT',
		label: 'Application et serveur libres',
		body: 'La synchronisation hébergée chiffre chaque fichier sur les appareils des membres avant l’envoi. Le serveur ne stocke que des données chiffrées et ne peut lire votre espace. Consultez le code sur GitHub ou hébergez le serveur chez vous.',
	},
	privacyMoreHeading: 'Inclus dans chaque espace de travail',
	privacyChecks: [
		'Fonctionnement hors ligne sur macOS, Windows et Linux',
		'Trousseau du système pour les clés API d’IA',
		'Approbations signées sur l’appareil et bac à sable pour les Orbs',
		'Permissions explicites vérifiées avant qu’une extension touche vos fichiers',
		'Identifiants stables malgré les déplacements et renommages',
		'Aucun compte requis pour travailler en local',
	],
	faqKicker: 'Questions',
	faqHeading: 'Questions fréquentes des équipes et bâtisseurs.',
	faqs: [
		{
			question:
				'Comment fonctionne le tarif pour une petite entreprise de 8 ou 15 personnes\u00a0?',
			answer:
				'Le propriétaire de l’espace choisit Standard (4\u00a0$\u00a0US/mois annuel, 1 espace, 1\u00a0Go) ou Plus (8\u00a0$\u00a0US/mois annuel, 10 espaces, 10\u00a0Go) et invite jusqu’à 20 membres. Rejoindre l’espace de quelqu’un d’autre est gratuit et compte dans le stockage du propriétaire. Vous pouvez aussi auto-héberger le serveur MIT sans frais de licence.',
		},
		{
			question:
				'Noura facture-t-il des crédits IA pour utiliser le Chat ou les Orbs\u00a0?',
			answer:
				'Non. Le Chat et les Orbs sont inclus gratuitement dans l’application de bureau sous licence MIT. Branchez vos clés API pour plus de 300 fournisseurs, utilisez ChatGPT Plus ou Pro ou lancez Ollama hors ligne sans marge de Noura.',
		},
		{
			question:
				'Une entreprise peut-elle séparer ses espaces par client ou service\u00a0?',
			answer:
				'Oui. Avec Plus, vous synchronisez jusqu’à 10 espaces distincts, chacun avec ses membres et ses extensions (avec option 100\u00a0Go). En local, le nombre d’espaces est illimité.',
		},
		{
			question: 'Y a-t-il un rabais étudiant, ou Noura est-il déjà gratuit\u00a0?',
			answer:
				'L’application de bureau est gratuite pour les étudiants comme pour tout le monde. La synchronisation Gratuite couvre aussi 1 espace, 100\u00a0Mo, des appareils illimités et jusqu’à 4 membres à 0\u00a0$.',
		},
	],
	ctaHeading: [
		'Commencez avec un dossier ouvert.',
		'Grandissez avec votre équipe et vos agents.',
	],
	ctaBody:
		'Téléchargez l’application pour macOS, Windows ou Linux. Activez les extensions adaptées à votre travail.',
	ctaDownload: 'Télécharger Noura',
	ctaProduct: 'Voir le produit',
	ctaPricing: 'Voir les tarifs',
};

const es: SolutionsCopy = {
	title: 'Soluciones para equipos, agentes de IA y desarrolladores · Noura',
	description:
		'Dirige tu empresa, tus Orbs autónomos, tu documentación técnica, tu archivo de investigación o tus estudios desde una carpeta Markdown abierta bajo licencia MIT.',
	eyebrow: 'Soluciones',
	heading: ['Un cerebro compartido.', 'A la medida de cada carpeta.'],
	intro:
		'Reúne el conocimiento de tu equipo, tus tareas, proyectos, horarios, transcripciones y agentes de IA autónomos en una sola carpeta Markdown bajo licencia MIT que te pertenece. Activa plugins integrados por carpeta hoy, o pídele al Chat que compile sin conexión un plugin aislado a medida.',
	primaryCta: 'Descargar Noura',
	secondaryCta: 'Explorar funciones',
	smallBusiness: {
		id: 'small-business',
		badge: 'Hasta 20 miembros · Desde $4 USD/mes',
		kicker: 'Pequeñas empresas y equipos',
		heading: [
			'Dirige tu empresa desde un',
			'cerebro compartido que es tuyo.',
		],
		lead: 'Las apps cerradas en la nube encierran los documentos de tu empresa, sus tareas y la memoria de tus agentes en bases propietarias con cuotas por asiento. Noura mantiene toda tu operación en una carpeta Markdown abierta donde tu equipo y tus agentes de IA trabajan juntos. Comparte sincronización cifrada de extremo a extremo hasta para 20 personas bajo un solo plan titular desde $4 USD al mes en facturación anual, o autoaloja el servidor MIT.',
		cards: [
			{
				title: 'Agentes que actúan en la carpeta de tu empresa',
				body: 'Como los documentos, minutas, tareas, proyectos y transcripciones viven en Markdown plano dentro de un directorio, Chat y Orbs crean y asignan tareas, actualizan proyectos y guardan memoria legible en Markdown.',
			},
			{
				title: 'Una aplicación modular que crece con tu equipo',
				body: 'Empieza con Tareas, Proyectos, Calendario, Voz, Chat y Orbs. Pídele al Chat crear plugins internos sin conexión, sobre una base preparada para crecer hacia futuros plugins de comunicación en equipo en la misma carpeta.',
			},
			{
				title: 'Precio predecible hasta para 20 miembros',
				body: 'Estándar ($4 USD/mes anual, 1 GB) y Plus ($8 USD/mes anual, 10 espacios, 10 a 100 GB) permiten a un titular invitar hasta a 20 miembros sin costo extra para ellos. O autoaloja el servidor MIT por $0.',
			},
			{
				title: 'Sincronización cifrada de conocimiento cero',
				body: 'Cada computadora cifra los archivos de clientes antes de subirlos. Los servidores alojados guardan solo datos cifrados y nunca leen tu espacio.',
			},
		],
		setupNote:
			'Recomendado: Estándar ($4 USD/mes anual) o Plus ($8 USD/mes anual, hasta 10 espacios)',
		plugins: ['Proyectos', 'Tareas', 'Calendario', 'Chat', 'Orbs', 'Transcripción'],
		ctaLabel: 'Comparar planes para equipos',
		ctaTarget: 'pricing',
		screen: 'tasks',
		alt: 'Tareas de proyecto en equipo agrupadas por fecha límite en Noura junto a los detalles de la tarea',
	},
	aiAgents: {
		id: 'ai-agents',
		badge: 'Gratis con tus claves u Ollama',
		kicker: 'Agentes de IA autónomos',
		heading: ['Delega trabajo recurrente', 'a Orbs aislados.'],
		lead: 'Las suites de agentes en la nube procesan el contexto de tu empresa en servidores ajenos y cobran créditos medidos por cada ejecución. Noura ejecuta Orbs proactivos directo en tu carpeta Markdown local dentro de un entorno aislado del sistema, pausa ante aprobaciones firmadas por tu dispositivo y cobra cero margen en créditos de IA.',
		cards: [
			{
				title: 'Horarios, vigilancia de carpetas y memoria en Markdown',
				body: 'Define un Orb en un archivo Markdown para preparar resúmenes matutinos, convertir transcripciones en tareas o vigilar carpetas de clientes. Su memoria persistente queda legible dentro de tu espacio.',
			},
			{
				title: 'Herramientas externas bajo demanda con Code Mode MCP',
				body: 'Code Mode MCP saliente deja que Chat y Orbs descubran y llamen herramientas externas solo cuando hacen falta, sin llenar cada solicitud con esquemas gigantes.',
			},
			{
				title: 'Entorno aislado del sistema y aprobaciones firmadas',
				body: 'Los Orbs corren comandos dentro de un entorno aislado del sistema con rastreo de riesgo. Borrar archivos, escribir fuera de alcance o contactar un servicio nuevo espera tu aprobación en escritorio o móvil.',
			},
			{
				title: 'Trae cualquier modelo, sin recargo por créditos',
				body: 'Usa claves API para más de 300 proveedores guardadas en el llavero del sistema, inicia sesión con ChatGPT Plus o Pro o corre Ollama sin conexión. Noura cobra cero recargo por tokens.',
			},
		],
		setupNote:
			'Incluido gratis en la app MIT de escritorio con tus propias claves u Ollama',
		plugins: ['Orbs', 'Chat', 'Tareas', 'Proyectos', 'Calendario'],
		ctaLabel: 'Descargar Noura gratis',
		ctaTarget: 'download',
		screen: 'ai',
		alt: 'Espacio de IA de Noura mostrando un agente que crea tareas y actualiza archivos en una carpeta local',
	},
	moreLead: [
		'Pensado también para desarrolladores, investigadores y estudiantes.',
		'La misma carpeta Markdown abierta se adapta al código, la escritura a largo plazo, las clases y Linux.',
	],
	secondary: [
		{
			id: 'developers',
			kicker: 'Desarrolladores y creadores con IA',
			title: 'Carpetas listas para Git, MCP bidireccional y plugins WebAssembly',
			lead: 'Edita especificaciones y tareas en Neovim, VS Code o scripts mientras Noura vigila los cambios en disco. Conecta agentes de código externos por el servidor MCP integrado, dale a Chat y Orbs acceso saliente por Code Mode MCP y crea plugins aislados en Rust, TypeScript o directo desde el Chat.',
			points: [
				'La aplicación de escritorio, los plugins y el servidor MCP integrado comparten el mismo núcleo en Rust.',
				'Crea plugins WebAssembly en Rust o TypeScript, o compila uno sin conexión dentro del Chat.',
				'Autoaloja el servidor de sincronización MIT en tu propia infraestructura.',
			],
			chips: ['MCP bidireccional', 'WebAssembly', 'Rust / TypeScript', 'MIT'],
			part: 'mcp',
			ctaLabel: 'Leer guía de autoalojamiento',
			ctaTarget: 'selfHosting',
		},
		{
			id: 'solo',
			kicker: 'Fundadores independientes e investigación',
			title: 'Un segundo cerebro personal que sobrevive a cualquier app',
			lead: 'Guarda artículos, borradores, PDF de referencia y planes diarios en una carpeta Markdown que respaldas con Time Machine, rsync o Git. Dicta sin conexión y deja que tus Orbs personales manejen resúmenes diarios y triage sobre tus archivos.',
			points: [
				'Pide al Chat o a Orbs programados extraer tareas, redactar resúmenes y guardar memoria en Markdown.',
				'Dicta sin conexión con modelos locales de voz dentro de Noura o pega el texto en tus apps de escritura.',
				'Trabaja 100 % sin conexión sin cuenta, o añade sincronización cifrada Gratis o Estándar entre tus equipos.',
			],
			chips: ['Dictado', 'Pestañas PDF', 'Orbs', 'Ollama'],
			part: 'calendar-day',
			ctaLabel: 'Explorar funciones',
			ctaTarget: 'product',
		},
		{
			id: 'students',
			kicker: 'Estudiantes y proyectos en grupo',
			title: 'Apuntes sin conexión, PDF del temario y sincronización gratis para 4',
			lead: 'Guarda cada apunte, PDF del programa y fecha de examen en una carpeta sin conexión en macOS, Windows o Linux por $0. Activa la sincronización cifrada Gratis para trabajos de hasta 4 compañeros y conserva todos tus archivos al graduarte.',
			points: [
				'Abre lecturas en PDF y diapositivas en pestañas junto a tus apuntes Markdown.',
				'Registra exámenes y entregas una sola vez para verlos en Tareas y en el Calendario.',
				'Transcribe sesiones de estudio en tu portátil sin subir audio a una nube externa.',
			],
			chips: ['App gratis', 'Sincro para 4', 'Sin conexión', 'Voz local'],
			part: 'task-rows',
			ctaLabel: 'Descargar gratis para tu portátil',
			ctaTarget: 'download',
		},
		{
			id: 'linux',
			kicker: 'Usuarios de Linux',
			title: 'Espacio nativo rápido en Rust con carpetas Markdown planas',
			lead: 'Ejecuta una aplicación nativa ligera en Rust en Linux con carpetas abiertas compatibles con Neovim, Helix, VS Code y Git. Activa Tareas, Proyectos, Calendario, Chat y Orbs gratis, y sincroniza entre Linux, macOS y Windows.',
			points: [
				'Compilado de forma nativa en Rust para abrir al instante y usar menos memoria que apps web empaquetadas.',
				'Borra la caché local de búsqueda cuando quieras y Noura reconstruye el mismo estado desde tus archivos.',
				'Sincroniza dispositivos ilimitados en el plan Gratis cifrado o corre el servidor MIT en tu propia máquina Linux.',
			],
			chips: ['Rust nativo', 'Tareas y Calendario', 'MIT', 'Autoalojable'],
			part: 'file-tree',
			ctaLabel: 'Descargar para Linux',
			ctaTarget: 'download',
		},
	],
	plannerKicker: 'Guía de configuración',
	plannerHeading: ['Ajusta la configuración', 'a tu semana.'],
	plannerIntro:
		'Elige un perfil para ver qué plugins activar, qué opción de sincronización encaja mejor y cómo organizar tu primera carpeta.',
	plannerPluginsLabel: 'Plugins por activar',
	plannerSyncLabel: 'Opción de sincronización',
	audiences: [
		{
			id: 'small-business',
			label: 'Pequeñas empresas',
			icon: BriefcaseIcon,
			tagline:
				'Un cerebro compartido de empresa para hasta 20 personas con sincronización cifrada.',
			plugins: [
				'Proyectos',
				'Tareas',
				'Calendario',
				'Chat',
				'Orbs',
				'Transcripción',
			],
			syncPlan:
				'Estándar ($4 USD/mes anual, 1 GB, 20 miembros) o Plus ($8 USD/mes anual, 10 espacios, 10 a 100 GB)',
			steps: [
				{
					title: 'Organiza los espacios de empresa o clientes',
					detail:
						'Usa un espacio compartido en Estándar o separa hasta 10 espacios de clientes en Plus.',
				},
				{
					title: 'Conecta el proveedor de IA aprobado',
					detail:
						'Guarda las claves API en el llavero del sistema y programa un Orb diario para resúmenes y atrasos.',
				},
				{
					title: 'Activa la sincronización cifrada',
					detail:
						'Invita hasta a 20 compañeros (unirse es gratis) o aloja el servidor MIT en tu infraestructura.',
				},
			],
			ctaLabel: 'Comparar planes de sincronización',
			ctaTarget: 'pricing',
		},
		{
			id: 'ai-agents',
			label: 'Agentes de IA',
			icon: OrbIcon,
			tagline: 'Orbs autónomos aislados sobre Markdown plano, sin recargo por créditos.',
			plugins: ['Orbs', 'Chat', 'Tareas', 'Proyectos', 'Calendario'],
			syncPlan:
				'Gratis en local con tus claves u Ollama, o con cualquier plan alojado o autoalojado',
			steps: [
				{
					title: 'Escribe un archivo de Orb en tu carpeta',
					detail:
						'Indica el horario o la carpeta vigilada, las instrucciones y las herramientas permitidas en Markdown.',
				},
				{
					title: 'Añade tu modelo y herramientas MCP',
					detail:
						'Guarda una clave API en el llavero del sistema o conecta Ollama, más las herramientas externas por Code Mode MCP.',
				},
				{
					title: 'Aprueba los pasos delicados en tu dispositivo',
					detail:
						'Deja que los Orbs ejecuten comandos en un entorno aislado y revisa aprobaciones firmadas desde escritorio o móvil.',
				},
			],
			ctaLabel: 'Descargar Noura gratis',
			ctaTarget: 'download',
		},
		{
			id: 'developers',
			label: 'Desarrolladores e IA',
			icon: CodeIcon,
			tagline: 'Markdown para Git, MCP bidireccional y plugins WebAssembly aislados.',
			plugins: ['Chat', 'Orbs', 'Tareas', 'Proyectos', 'Plugins propios'],
			syncPlan: 'Git, sincronización Plus o servidor MIT autoalojado',
			steps: [
				{
					title: 'Guarda especificaciones y tareas en Markdown',
					detail:
						'Edita archivos desde tu editor de código mientras Noura vigila el disco y marca conflictos.',
				},
				{
					title: 'Configura MCP en ambos sentidos',
					detail:
						'Conecta agentes externos al servidor MCP integrado y da acceso saliente por Code Mode MCP a Chat y Orbs.',
				},
				{
					title: 'Crea un plugin a medida',
					detail:
						'Desarrolla un plugin WebAssembly en Rust o TypeScript, o pídele al Chat que compile uno sin conexión.',
				},
			],
			ctaLabel: 'Leer guía de autoalojamiento',
			ctaTarget: 'selfHosting',
		},
		{
			id: 'solo',
			label: 'Independientes e investigación',
			icon: StickyNoteIcon,
			tagline: 'Segundo cerebro en Markdown con voz local y Orbs personales.',
			plugins: ['Tareas', 'Calendario', 'Dictado', 'Chat', 'Orbs'],
			syncPlan: 'Sin conexión (sin cuenta) o sincronización Gratis / Estándar',
			steps: [
				{
					title: 'Abre tu carpeta de notas',
					detail:
						'Mantén PDF, imágenes y notas Markdown juntos para que la búsqueda cubra cada borrador y cita.',
				},
				{
					title: 'Descarga un modelo de voz local',
					detail:
						'Dicta ideas sin conexión en Noura o pega el texto reconocido en tus apps de escritura.',
				},
				{
					title: 'Añade Ollama o tu propia clave API',
					detail:
						'Corre un Orb matutino personal en tu propia máquina o con el proveedor en la nube que elijas.',
				},
			],
			ctaLabel: 'Explorar funciones',
			ctaTarget: 'product',
		},
		{
			id: 'students',
			label: 'Estudiantes',
			icon: BookOpenIcon,
			tagline: 'Una carpeta sin conexión por semestre, app y sincronización para 4 gratis.',
			plugins: ['Tareas', 'Calendario', 'Transcripción', 'Chat (opcional)'],
			syncPlan: 'Sincronización Gratis: 1 espacio, 100 MB, hasta 4 miembros',
			steps: [
				{
					title: 'Crea una carpeta para el semestre',
					detail:
						'Añade una subcarpeta por materia para apuntes en Markdown y PDF del temario.',
				},
				{
					title: 'Activa Tareas y Calendario',
					detail:
						'Registra exámenes y entregas una sola vez para verlos en Tareas y en el Calendario.',
				},
				{
					title: 'Comparte proyectos en grupo gratis',
					detail:
						'Invita hasta a 3 compañeros en el plan Gratis cuando empiece un trabajo en equipo.',
				},
			],
			ctaLabel: 'Descargar Noura gratis',
			ctaTarget: 'download',
		},
		{
			id: 'linux',
			label: 'Usuarios de Linux',
			icon: TerminalIcon,
			tagline:
				'Notas, tareas, calendario y agentes de código abierto MIT escritos en Rust.',
			plugins: ['Tareas', 'Proyectos', 'Calendario', 'Chat', 'Orbs'],
			syncPlan:
				'Sincronización Gratis cifrada (100 MB, dispositivos ilimitados) o servidor MIT autoalojado',
			steps: [
				{
					title: 'Abre cualquier carpeta local',
					detail:
						'Guarda tus notas Markdown y archivos en directorios compatibles con Neovim, Helix y Git.',
				},
				{
					title: 'Activa los plugins integrados gratis',
					detail:
						'Usa Tareas, Proyectos, Calendario, Chat y Orbs nativamente en Linux sin complementos de pago.',
				},
				{
					title: 'Sincroniza Linux, macOS y Windows',
					detail:
						'Conecta dispositivos ilimitados con el plan Gratis cifrado o ejecuta el servidor MIT en tu propia máquina.',
				},
			],
			ctaLabel: 'Descargar Noura gratis',
			ctaTarget: 'download',
		},
	],
	privacyId: 'privacy',
	privacyKicker: 'Propiedad por diseño',
	privacyHeading: ['Tus archivos siguen siendo tuyos.', 'En cualquier plan.'],
	privacyStats: [
		{
			value: '0',
			label: 'Analíticas o rastreadores de fallos en la app',
			detail:
				'La aplicación de escritorio no envía telemetría ni reportes de fallos. El sitio web cuenta visitas sin cookies.',
		},
		{
			value: '100%',
			label: 'Archivos Markdown planos en tu disco',
			detail:
				'Tu carpeta guarda los archivos reales. Respáldala, llévala en Git o ábrela en otra aplicación cuando quieras.',
		},
	],
	privacyTall: {
		badge: 'Cifrado de extremo a extremo',
		value: 'MIT',
		label: 'App y servidor de código abierto',
		body: 'La sincronización alojada cifra cada archivo en los dispositivos de los miembros antes de subirlo. El servidor solo guarda datos cifrados y no puede leer tu espacio. Revisa el código en GitHub o ejecuta el servidor en tu propia máquina.',
	},
	privacyMoreHeading: 'Incluido en cada espacio de trabajo',
	privacyChecks: [
		'Funciona sin conexión en macOS, Windows y Linux',
		'Llavero del sistema para claves API de IA',
		'Aprobaciones firmadas en el dispositivo y entorno aislado para Orbs',
		'Permisos verificados antes de que un plugin toque tus archivos',
		'Identificadores estables que sobreviven a movimientos y renombrados',
		'Sin cuenta obligatoria para espacios locales',
	],
	faqKicker: 'Preguntas',
	faqHeading: 'Dudas habituales de equipos y desarrolladores.',
	faqs: [
		{
			question: '¿Cómo funciona el precio para una pequeña empresa de 8 o 15 personas?',
			answer:
				'Quien administra el espacio elige Estándar ($4 USD/mes anual, 1 espacio, 1 GB) o Plus ($8 USD/mes anual, 10 espacios, 10 GB) e invita hasta a 20 miembros. Unirse al espacio de otra persona es gratis y usa el almacenamiento del titular. También puedes autoalojar el servidor MIT sin costo de licencia.',
		},
		{
			question: '¿Noura cobra créditos de IA medidos por usar Chat u Orbs?',
			answer:
				'No. Chat y Orbs vienen incluidos gratis en la aplicación de escritorio MIT. Conecta tus propias claves API para más de 300 proveedores, inicia sesión con ChatGPT Plus o Pro o corre Ollama sin conexión, con cero recargo de Noura.',
		},
		{
			question:
				'¿Una empresa puede separar espacios por cliente o departamento?',
			answer:
				'Sí. Con Plus puedes sincronizar hasta 10 espacios distintos, cada uno con sus propios miembros y plugins activados (con opción de 100 GB). Los espacios locales no tienen límite.',
		},
		{
			question: '¿Hay descuento para estudiantes o Noura ya es gratis?',
			answer:
				'La aplicación de escritorio es gratis para estudiantes y para todo el mundo. La sincronización Gratis también cubre 1 espacio, 100 MB, dispositivos ilimitados y hasta 4 miembros para trabajos en grupo por $0.',
		},
	],
	ctaHeading: [
		'Empieza con una carpeta abierta.',
		'Crece con tu equipo y tus agentes.',
	],
	ctaBody:
		'Descarga la aplicación de escritorio para macOS, Windows o Linux. Activa los plugins que encajen con tu trabajo.',
	ctaDownload: 'Descargar Noura',
	ctaProduct: 'Explorar el producto',
	ctaPricing: 'Ver precios',
};

export const solutionsCopy: Record<Locale, SolutionsCopy> = { en, fr, es };
