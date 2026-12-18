/**
 * Copy for the Solutions page (EN and FR).
 * Every claim reflects shipped Noura features and plan limits.
 */
import type { Component } from 'svelte';
import type { PartName } from '$lib/components/AppPart.svelte';
import type { Locale } from '$lib/i18n';

import BookOpenIcon from '$lib/components/icons/book-open.svelte';
import BriefcaseIcon from '$lib/components/icons/briefcase.svelte';
import CodeIcon from '$lib/components/icons/code.svelte';
import StickyNoteIcon from '$lib/components/icons/sticky-note.svelte';
import TerminalIcon from '$lib/components/icons/terminal.svelte';

export type AudienceId =
	'students' | 'small-business' | 'solo' | 'developers' | 'linux';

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
	id: 'students' | 'small-business';
	badge: string;
	kicker: string;
	heading: [string, string];
	lead: string;
	cards: ReadonlyArray<{ title: string; body: string }>;
	setupNote: string;
	plugins: ReadonlyArray<string>;
	ctaLabel: string;
	ctaTarget: 'download' | 'pricing';
	screen: 'files' | 'tasks';
	alt: string;
}

export interface SecondarySolution {
	id: 'solo' | 'developers' | 'linux';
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
	students: FeaturedSolution;
	smallBusiness: FeaturedSolution;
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
	title: 'Workspace Solutions for Students, Teams & Builders · Noura',
	description:
		'See how students, small businesses, solo researchers, and developers configure Noura with plain Markdown files, modular plugins, and end-to-end encrypted sync.',
	eyebrow: 'Solutions',
	heading: ['One simple core.', 'Shaped for each workspace.'],
	intro:
		'Replace separate notes, to-do, calendar, project board, and transcription apps with one folder on your computer. Toggle built-in plugins per workspace and keep everything in plain Markdown.',
	primaryCta: 'Download Noura',
	secondaryCta: 'Explore product features',
	students: {
		id: 'students',
		badge: 'Free app + Free sync',
		kicker: 'Students & education',
		heading: ['Keep every course and deadline', 'in one offline folder.'],
		lead: 'Campus Wi-Fi drops out and student budgets stay tight. Noura runs offline on macOS, Windows, and Linux for $0, opens syllabus PDFs beside your Markdown notes, and leaves you with files you still own after graduation.',
		cards: [
			{
				title: 'Course notes beside syllabus PDFs',
				body: 'Open lecture slides and readings next to your notes, then search across the whole semester from the command palette.',
			},
			{
				title: 'Assignments on one calendar',
				body: 'Turn syllabus milestones into dated tasks and view exams, labs, and weekly blocks in the same month or week grid.',
			},
			{
				title: 'Group projects up to 4 classmates',
				body: 'Turn on the Free sync plan (100 MB, 1 workspace, 4 members) to share notes and split tasks across laptops.',
			},
			{
				title: 'On-device lecture transcription',
				body: 'Run local speech-to-text models on your computer to transcribe study sessions without uploading audio to a third-party cloud.',
			},
		],
		setupNote: 'Recommended: Free app + Free sync (100 MB, 4 members)',
		plugins: ['Tasks', 'Calendar', 'Transcription', 'AI (optional)'],
		ctaLabel: 'Download free for your laptop',
		ctaTarget: 'download',
		screen: 'files',
		alt: 'Markdown notes open in Noura beside organized course and project folders',
	},
	smallBusiness: {
		id: 'small-business',
		badge: 'Up to 20 members · From $4/mo',
		kicker: 'Small businesses & teams',
		heading: ['Notes, boards, and encrypted sync', 'without per-tool bloat.'],
		lead: 'Small teams lose hours bouncing between a wiki, a task tracker, and meeting transcripts. Put client briefs, project boards, and schedules in one desktop workspace, synced end-to-end for up to 20 people from $4 a month per person billed yearly.',
		cards: [
			{
				title: 'Meeting notes tied to project boards',
				body: 'Write notes during client calls, turn open questions into assigned tasks, and track stages on project boards in the same folder.',
			},
			{
				title: 'Zero-knowledge sync for client files',
				body: 'Each computer encrypts files before upload. The sync server stores only encrypted data, so hosting servers cannot read client files.',
			},
			{
				title: 'Weekday routines with Orbs',
				body: 'Define an Orb in a file to review overdue tasks every weekday morning or summarize meeting transcripts using the AI provider your company approves.',
			},
			{
				title: 'Hosted plans or MIT self-hosting',
				body: 'Pick Standard ($4/mo yearly, 1 GB, 20 members), Plus ($8/mo yearly, 10 workspaces, 10 to 100 GB), or deploy the MIT sync server in-house.',
			},
		],
		setupNote:
			'Recommended: Standard ($4/mo yearly) or Plus ($8/mo yearly, up to 100 GB)',
		plugins: ['Projects', 'Tasks', 'Calendar', 'AI & Orbs', 'Transcription'],
		ctaLabel: 'Compare team sync plans',
		ctaTarget: 'pricing',
		screen: 'tasks',
		alt: 'Project tasks grouped by due date in Noura alongside task details',
	},
	moreLead: [
		'Built for solo craft and developer workflows too.',
		'Same plain-file foundation, tuned to deeper research or code.',
	],
	secondary: [
		{
			id: 'solo',
			kicker: 'Solo makers & researchers',
			title: 'A personal archive readable ten years from now',
			lead: 'Keep reference PDFs, long-form drafts, and daily schedules in one folder you can back up with Time Machine, rsync, or Git. Dictate offline with on-device speech models and connect Ollama or your own API key.',
			points: [
				'Dictate into Noura or paste transcribed speech into other desktop apps.',
				'Search across every note, PDF filename, and task offline in milliseconds.',
				'Sync across your own computers with Free or Standard sync, or stay offline.',
			],
			chips: ['Dictation', 'PDF tabs', 'Ollama', 'Offline'],
			part: 'calendar-day',
			ctaLabel: 'Explore product features',
			ctaTarget: 'product',
		},
		{
			id: 'developers',
			kicker: 'Developers & AI builders',
			title: 'Git-friendly files, built-in MCP, and Wasm plugins',
			lead: 'Edit Markdown and YAML frontmatter in Vim, VS Code, or scripts while Noura watches disk changes. Connect external coding agents over MCP and author sandboxed workspace plugins in TypeScript or Rust.',
			points: [
				'The desktop app and MCP server call the same Rust core services.',
				'Build custom views with the TypeScript kit or Rust SDK on Wasmtime.',
				'Self-host the MIT sync server on SQLite or PostgreSQL.',
			],
			chips: ['MCP', 'Wasmtime', 'TypeScript / Rust', 'MIT'],
			part: 'mcp',
			ctaLabel: 'Read self-hosting guide',
			ctaTarget: 'selfHosting',
		},
		{
			id: 'linux',
			kicker: 'Linux users',
			title: 'Free MIT notes, tasks, and calendar written in Rust',
			lead: 'Stop stitching Electron wrappers together on Linux. Get a fast native Rust workspace with plain Markdown folders, built-in Tasks and Calendar, and free cross-device or self-hosted E2EE sync.',
			points: [
				'Runs offline natively on Linux with far less RAM than Electron apps.',
				'Edit the same Markdown files in Neovim, Helix, VS Code, or Git.',
				'Sync across Linux, Mac, and Windows with Free E2EE or self-hosted MIT server.',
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
		'Select a profile to see which plugins to switch on, which sync tier fits, and how to set up your first folder.',
	plannerPluginsLabel: 'Plugins to turn on',
	plannerSyncLabel: 'Sync option',
	audiences: [
		{
			id: 'students',
			label: 'Students',
			icon: BookOpenIcon,
			tagline: 'One offline folder per semester, zero subscription cost.',
			plugins: ['Tasks', 'Calendar', 'Transcription'],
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
						'Invite up to 3 teammates on Free sync when a class project starts.',
				},
			],
			ctaLabel: 'Download Noura free',
			ctaTarget: 'download',
		},
		{
			id: 'small-business',
			label: 'Small businesses',
			icon: BriefcaseIcon,
			tagline: 'Shared workspaces for up to 20 people with encrypted sync.',
			plugins: ['Projects', 'Tasks', 'Calendar', 'AI & Orbs', 'Transcription'],
			syncPlan:
				'Standard ($4/mo yearly, 1 GB, 20 members) or Plus ($8/mo yearly, 10 workspaces, 10 to 100 GB)',
			steps: [
				{
					title: 'Set up team workspaces',
					detail:
						'Use one workspace on Standard or separate client spaces on Plus (up to 10 workspaces).',
				},
				{
					title: 'Connect your approved AI provider',
					detail:
						'Store API keys in each OS credential store and add a weekday Orb for status checks.',
				},
				{
					title: 'Turn on encrypted sync',
					detail:
						'Invite teammates up to 20 members, or host the MIT sync server on company hardware.',
				},
			],
			ctaLabel: 'Compare sync plans',
			ctaTarget: 'pricing',
		},
		{
			id: 'solo',
			label: 'Solo & research',
			icon: StickyNoteIcon,
			tagline: 'Plain Markdown archive with local voice and full-text search.',
			plugins: ['Dictation', 'Calendar', 'AI'],
			syncPlan: 'Offline (no account) or Free / Standard sync across devices',
			steps: [
				{
					title: 'Point Noura at your notes folder',
					detail:
						'Keep PDFs, images, and Markdown notes together so search indexes every quote.',
				},
				{
					title: 'Download an on-device speech model',
					detail:
						'Dictate ideas offline into Noura or paste them into your writing apps.',
				},
				{
					title: 'Add Ollama or an API key',
					detail:
						'Query your archive on your machine or with your chosen cloud provider.',
				},
			],
			ctaLabel: 'Explore product features',
			ctaTarget: 'product',
		},
		{
			id: 'developers',
			label: 'Developers & AI',
			icon: CodeIcon,
			tagline: 'Plain files for Git, MCP for agents, Wasmtime for extensions.',
			plugins: ['AI', 'Tasks', 'Projects', 'Custom Wasm plugins'],
			syncPlan: 'Git, Plus sync, or self-hosted MIT sync server',
			steps: [
				{
					title: 'Keep specs and tasks in Markdown',
					detail:
						'Edit files in your code editor while Noura reloads disk updates and flags conflicts.',
				},
				{
					title: 'Copy the MCP config',
					detail:
						'Connect trusted coding assistants to read and update tasks through the Rust core.',
				},
				{
					title: 'Ship a custom plugin',
					detail:
						'Use the TypeScript kit or Rust SDK to add views scoped to your workflow.',
				},
			],
			ctaLabel: 'Read self-hosting guide',
			ctaTarget: 'selfHosting',
		},
		{
			id: 'linux',
			label: 'Linux users',
			icon: TerminalIcon,
			tagline:
				'MIT open-source notes, free Tasks, and Calendar built natively for Linux.',
			plugins: ['Tasks', 'Projects', 'Calendar', 'AI & MCP'],
			syncPlan:
				'Free E2EE sync (100 MB, unlimited devices) or self-hosted MIT sync server',
			steps: [
				{
					title: 'Point Noura at any local folder',
					detail:
						'Keep your Markdown notes and reference files in plain directories compatible with Neovim, Helix, and Git.',
				},
				{
					title: 'Turn on Tasks and Calendar free',
					detail:
						'Use native Tasks, Projects, and Calendar Wasm plugins directly on Linux with no paid add-ons.',
				},
				{
					title: 'Sync across Linux, Mac, and Windows',
					detail:
						'Connect your devices with Free hosted E2EE sync or run the MIT Rust sync server on your own machine.',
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
			label: 'Plain files on your disk',
			detail:
				'Your folder holds the real files. Back it up, move it, or open it in another app at any time.',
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
		'OS credential store for AI provider keys',
		'Explicit permissions checked before any plugin touches your files',
		'Stable object IDs that survive moves and renames',
		'Conflict review for overlapping external edits',
		'No account required for local workspaces',
	],
	faqKicker: 'Questions',
	faqHeading: 'Common questions from students and teams.',
	faqs: [
		{
			question: 'Is there a student discount, or is Noura already free?',
			answer:
				'The desktop app is free for students and everyone else. Free sync also covers 1 workspace, 100 MB, unlimited devices, and up to 4 members for group projects at $0.',
		},
		{
			question: 'How does pricing work for a small business of 8 or 15 people?',
			answer:
				'Each person on a paid sync plan pays $4 a month billed yearly on Standard (1 workspace, 1 GB, up to 20 members) or $8 a month billed yearly on Plus (10 workspaces, 10 GB, up to 20 members). You can also self-host the MIT sync server at no license fee.',
		},
		{
			question:
				'Can a small business separate workspaces by client or department?',
			answer:
				'Yes. On Plus you can sync up to 10 separate workspaces with different members and plugins enabled in each one. Local workspaces have no count limit.',
		},
		{
			question: 'Does Noura train AI models on student or company notes?',
			answer:
				'No. Noura does not run its own AI model host. AI requests go from your computer to the provider you configured, or stay local when you use Ollama.',
		},
	],
	ctaHeading: ['Try Noura with one folder.', 'Scale when your team is ready.'],
	ctaBody:
		'Download the desktop app for macOS, Windows, or Linux. Switch on the plugins that fit your work.',
	ctaDownload: 'Download Noura',
	ctaProduct: 'Explore product',
	ctaPricing: 'View pricing',
};

const fr: SolutionsCopy = {
	title: 'Solutions pour étudiants, PME et développeurs · Noura',
	description:
		'Voyez comment étudiants, petites équipes, chercheurs et développeurs configurent Noura avec fichiers Markdown, extensions et synchro chiffrée.',
	eyebrow: 'Solutions',
	heading: ['Un même cœur simple.', 'Adapté à chaque espace.'],
	intro:
		'Remplacez vos applications séparées de notes, tâches, calendrier, tableaux et transcription par un seul dossier sur votre ordinateur. Activez les extensions espace par espace et gardez tout en Markdown.',
	primaryCta: 'Télécharger Noura',
	secondaryCta: 'Voir les fonctionnalités',
	students: {
		id: 'students',
		badge: 'App gratuite + Synchro gratuite',
		kicker: 'Étudiants et études',
		heading: ['Gardez chaque cours et remise', 'dans un dossier hors ligne.'],
		lead: 'Le Wi-Fi sur le campus coupe et le budget étudiant reste serré. Noura fonctionne hors ligne sur macOS, Windows et Linux pour 0\u00a0$, ouvre vos PDF de cours à côté de vos notes Markdown et vous laisse des fichiers que vous possédez encore après le diplôme.',
		cards: [
			{
				title: 'Notes de cours à côté des PDF',
				body: 'Ouvrez diapositives et lectures obligatoires près de vos notes, puis cherchez dans toute la session depuis la palette de commandes.',
			},
			{
				title: 'Remises sur un seul calendrier',
				body: 'Transformez votre plan de cours en tâches datées et voyez examens, laboratoires et blocs d’étude dans la même grille.',
			},
			{
				title: 'Travaux d’équipe jusqu’à 4 étudiants',
				body: 'Activez le forfait Gratuit (100\u00a0Mo, 1 espace, 4 membres) pour partager les notes et répartir les tâches entre ordinateurs.',
			},
			{
				title: 'Transcription locale sur l’appareil',
				body: 'Exécutez des modèles vocaux sur votre ordinateur pour transcrire vos séances d’étude sans envoyer l’audio vers un nuage tiers.',
			},
		],
		setupNote:
			'Conseillé : application gratuite + synchro Gratuite (100\u00a0Mo, 4 membres)',
		plugins: ['Tâches', 'Calendrier', 'Transcription', 'IA (facultative)'],
		ctaLabel: 'Télécharger gratuitement',
		ctaTarget: 'download',
		screen: 'files',
		alt: 'Notes Markdown ouvertes dans Noura à côté de dossiers de cours et de projets',
	},
	smallBusiness: {
		id: 'small-business',
		badge: 'Jusqu’à 20 membres · Dès 4\u00a0$ US/mois',
		kicker: 'Petites entreprises et équipes',
		heading: [
			'Notes, tableaux et synchro chiffrée',
			'sans multiplier les abonnements.',
		],
		lead: 'Les petites équipes perdent des heures entre un wiki, un gestionnaire de tâches et des comptes rendus épars. Réunissez dossiers clients, tableaux de projet et horaires dans un seul espace synchronisé de bout en bout jusqu’à 20 personnes, dès 4\u00a0$ US par mois par personne (facturation annuelle).',
		cards: [
			{
				title: 'Comptes rendus reliés aux tableaux de projet',
				body: 'Prenez des notes pendant les appels clients, convertissez les points ouverts en tâches assignées et suivez les étapes dans le même dossier.',
			},
			{
				title: 'Synchro à connaissance nulle pour vos clients',
				body: 'Chaque ordinateur chiffre les fichiers avant l’envoi. Le serveur ne conserve que des données chiffrées et ne peut lire aucun dossier client.',
			},
			{
				title: 'Routines de semaine avec les Orbs',
				body: 'Définissez un Orb dans un fichier pour relever les retards chaque matin de semaine ou résumer un appel avec le fournisseur d’IA retenu par votre entreprise.',
			},
			{
				title: 'Forfaits hébergés ou auto-hébergement MIT',
				body: 'Choisissez Standard (4\u00a0$ US/mois annuel, 1\u00a0Go, 20 membres), Plus (8\u00a0$ US/mois annuel, 10 espaces, 10 à 100\u00a0Go) ou déployez le serveur MIT à l’interne.',
			},
		],
		setupNote:
			'Conseillé : Standard (4\u00a0$ US/mois annuel) ou Plus (8\u00a0$ US/mois annuel, jusqu’à 100\u00a0Go)',
		plugins: ['Projets', 'Tâches', 'Calendrier', 'IA et Orbs', 'Transcription'],
		ctaLabel: 'Comparer les forfaits d’équipe',
		ctaTarget: 'pricing',
		screen: 'tasks',
		alt: 'Tâches de projet groupées par date d’échéance dans Noura avec panneau de détail',
	},
	moreLead: [
		'Conçu aussi pour la recherche autonome et les développeurs.',
		'La même base de fichiers simples, adaptée à la rédaction ou au code.',
	],
	secondary: [
		{
			id: 'solo',
			kicker: 'Autonomes et recherche',
			title: 'Une archive personnelle lisible dans dix ans',
			lead: 'Rassemblez PDF de référence, brouillons et horaires dans un dossier que vous sauvegardez avec Time Machine, rsync ou Git. Dictez hors ligne avec des modèles locaux et branchez Ollama ou votre clé API.',
			points: [
				'Dictez dans Noura ou collez le texte transcrit dans vos autres applications.',
				'Cherchez dans toutes vos notes, noms de PDF et tâches hors ligne.',
				'Synchronisez entre vos ordinateurs avec Gratuit ou Standard, ou restez hors ligne.',
			],
			chips: ['Dictée', 'Onglets PDF', 'Ollama', 'Hors ligne'],
			part: 'calendar-day',
			ctaLabel: 'Voir les fonctionnalités',
			ctaTarget: 'product',
		},
		{
			id: 'developers',
			kicker: 'Développeurs et bâtisseurs IA',
			title: 'Fichiers prêts pour Git, MCP intégré et extensions Wasm',
			lead: 'Éditez Markdown et métadonnées YAML dans Vim, VS Code ou des scripts pendant que Noura surveille le disque. Connectez vos agents de code via MCP et écrivez des extensions isolées en TypeScript ou Rust.',
			points: [
				'L’application et le serveur MCP appellent les mêmes services Rust.',
				'Créez vos vues avec le kit TypeScript ou le SDK Rust sur Wasmtime.',
				'Auto-hébergez le serveur MIT sur SQLite ou PostgreSQL.',
			],
			chips: ['MCP', 'Wasmtime', 'TypeScript / Rust', 'MIT'],
			part: 'mcp',
			ctaLabel: 'Lire le guide d’auto-hébergement',
			ctaTarget: 'selfHosting',
		},
		{
			id: 'linux',
			kicker: 'Utilisateurs Linux',
			title: 'Notes, tâches et calendrier libres écrits en Rust',
			lead: 'Fini les applications Electron lourdes sur Linux. Profitez d’un binaire Rust vif sur de simples dossiers Markdown avec Tâches, Calendrier et synchro chiffrée gratuite ou auto-hébergée.',
			points: [
				'Tourne nativement hors ligne sur Linux avec bien moins de RAM.',
				'Éditez les mêmes fichiers Markdown dans Neovim, Helix, VS Code ou Git.',
				'Synchronisez Linux, Mac et Windows sur forfait Gratuit ou serveur MIT.',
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
		'Choisissez un profil pour voir quelles extensions activer, quel forfait de synchronisation convient et comment structurer votre premier dossier.',
	plannerPluginsLabel: 'Extensions à activer',
	plannerSyncLabel: 'Option de synchronisation',
	audiences: [
		{
			id: 'students',
			label: 'Étudiants',
			icon: BookOpenIcon,
			tagline: 'Un dossier hors ligne par session, sans frais d’abonnement.',
			plugins: ['Tâches', 'Calendrier', 'Transcription'],
			syncPlan: 'Synchro Gratuite : 1 espace, 100\u00a0Mo, jusqu’à 4 membres',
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
			id: 'small-business',
			label: 'Petites entreprises',
			icon: BriefcaseIcon,
			tagline: 'Espaces partagés jusqu’à 20 personnes avec synchro chiffrée.',
			plugins: [
				'Projets',
				'Tâches',
				'Calendrier',
				'IA et Orbs',
				'Transcription',
			],
			syncPlan:
				'Standard (4\u00a0$ US/mois annuel, 1\u00a0Go, 20 membres) ou Plus (8\u00a0$ US/mois annuel, 10 espaces, 10 à 100\u00a0Go)',
			steps: [
				{
					title: 'Structurer les espaces d’équipe',
					detail:
						'Utilisez un espace sur Standard ou séparez vos clients sur Plus (jusqu’à 10 espaces).',
				},
				{
					title: 'Brancher le fournisseur d’IA retenu',
					detail:
						'Gardez les clés dans le trousseau du système et ajoutez un Orb matinal pour les suivis.',
				},
				{
					title: 'Activer la synchro chiffrée',
					detail:
						'Invitez jusqu’à 20 membres, ou hébergez le serveur MIT sur vos propres serveurs.',
				},
			],
			ctaLabel: 'Comparer les forfaits',
			ctaTarget: 'pricing',
		},
		{
			id: 'solo',
			label: 'Autonomes et recherche',
			icon: StickyNoteIcon,
			tagline: 'Archive Markdown durable avec voix et recherche locales.',
			plugins: ['Dictée', 'Calendrier', 'IA'],
			syncPlan: 'Hors ligne (sans compte) ou synchro Gratuite / Standard',
			steps: [
				{
					title: 'Ouvrir votre dossier de notes',
					detail:
						'Gardez PDF, images et notes Markdown ensemble pour indexer chaque citation.',
				},
				{
					title: 'Télécharger un modèle vocal local',
					detail:
						'Dictez hors ligne dans Noura ou collez le texte dans vos logiciels d’écriture.',
				},
				{
					title: 'Ajouter Ollama ou une clé API',
					detail:
						'Interrogez votre archive en local ou via votre fournisseur infonuagique.',
				},
			],
			ctaLabel: 'Voir les fonctionnalités',
			ctaTarget: 'product',
		},
		{
			id: 'developers',
			label: 'Développeurs et IA',
			icon: CodeIcon,
			tagline:
				'Fichiers simples pour Git, MCP pour les agents, Wasmtime pour les extensions.',
			plugins: ['IA', 'Tâches', 'Projets', 'Extensions Wasm'],
			syncPlan: 'Git, synchro Plus ou serveur MIT auto-hébergé',
			steps: [
				{
					title: 'Garder spécifications et tâches en Markdown',
					detail:
						'Éditez les fichiers dans votre éditeur de code pendant que Noura recharge le disque.',
				},
				{
					title: 'Copier la configuration MCP',
					detail:
						'Connectez vos assistants de code de confiance au noyau Rust.',
				},
				{
					title: 'Publier une extension sur mesure',
					detail:
						'Utilisez le kit TypeScript ou le SDK Rust pour ajouter des vues propres à votre flux.',
				},
			],
			ctaLabel: 'Lire le guide d’auto-hébergement',
			ctaTarget: 'selfHosting',
		},
		{
			id: 'linux',
			label: 'Utilisateurs Linux',
			icon: TerminalIcon,
			tagline:
				'Notes libres sous licence MIT, tâches et calendrier gratuits pensés pour Linux.',
			plugins: ['Tâches', 'Projets', 'Calendrier', 'IA et MCP'],
			syncPlan:
				'Synchro Gratuite E2EE (100\u00a0Mo, appareils illimités) ou serveur MIT auto-hébergé',
			steps: [
				{
					title: 'Ouvrir un dossier local',
					detail:
						'Gardez vos notes Markdown et fichiers dans des répertoires compatibles avec Neovim, Helix et Git.',
				},
				{
					title: 'Activer Tâches et Calendrier gratuitement',
					detail:
						'Profitez d’extensions WebAssembly natives directement sur Linux sans module payant.',
				},
				{
					title: 'Synchroniser Linux, Mac et Windows',
					detail:
						'Reliez vos postes avec la synchro Gratuite chiffrée ou hébergez le serveur MIT en Rust.',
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
			label: 'Fichiers simples sur votre disque',
			detail:
				'Votre dossier contient les vrais fichiers. Sauvegardez-le, déplacez-le ou ouvrez-le ailleurs en tout temps.',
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
		'Permissions explicites vérifiées avant qu’une extension touche vos fichiers',
		'Identifiants stables malgré les déplacements et renommages',
		'Revue des conflits lors de modifications externes simultanées',
		'Aucun compte requis pour travailler en local',
	],
	faqKicker: 'Questions',
	faqHeading: 'Questions fréquentes des étudiants et des équipes.',
	faqs: [
		{
			question: 'Y a-t-il un rabais étudiant, ou Noura est-il déjà gratuit ?',
			answer:
				'L’application de bureau est gratuite pour les étudiants comme pour tout le monde. La synchronisation Gratuite couvre aussi 1 espace, 100\u00a0Mo, des appareils illimités et jusqu’à 4 membres à 0\u00a0$.',
		},
		{
			question:
				'Comment fonctionne le tarif pour une petite entreprise de 8 ou 15 personnes ?',
			answer:
				'Chaque membre sur un forfait payant paie 4\u00a0$ US par mois (facturation annuelle) pour Standard (1 espace, 1\u00a0Go, jusqu’à 20 membres) ou 8\u00a0$ US par mois (facturation annuelle) pour Plus (10 espaces, 10\u00a0Go, jusqu’à 20 membres). Vous pouvez aussi auto-héberger le serveur MIT sans frais de licence.',
		},
		{
			question:
				'Une petite entreprise peut-elle séparer ses espaces par client ou service ?',
			answer:
				'Oui. Avec Plus, vous synchronisez jusqu’à 10 espaces distincts, chacun avec ses membres et ses extensions. En local, le nombre d’espaces est illimité.',
		},
		{
			question:
				'Noura entraîne-t-il des modèles IA sur les notes des étudiants ou entreprises ?',
			answer:
				'Non. Noura n’héberge pas de modèles d’IA. Les requêtes partent de votre ordinateur vers le fournisseur que vous configurez, ou restent en local avec Ollama.',
		},
	],
	ctaHeading: [
		'Essayez Noura avec un dossier.',
		'Passez en équipe quand vous êtes prêt.',
	],
	ctaBody:
		'Téléchargez l’application pour macOS, Windows ou Linux. Activez les extensions adaptées à votre travail.',
	ctaDownload: 'Télécharger Noura',
	ctaProduct: 'Voir le produit',
	ctaPricing: 'Voir les tarifs',
};

export const solutionsCopy: Record<Locale, SolutionsCopy> = { en, fr };
