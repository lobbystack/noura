/**
 * Copy for the Product page (EN and FR).
 * Every claim reflects shipped Noura features in this repository.
 */
import type { Component } from 'svelte';
import type { PartName } from '$lib/components/AppPart.svelte';
import type { Locale } from '$lib/i18n';
import type { ProductSlug } from '$lib/product-pages';

import CalendarIcon from '$lib/components/icons/calendar.svelte';
import CheckSquareIcon from '$lib/components/icons/check-square.svelte';
import CodeIcon from '$lib/components/icons/code.svelte';
import CpuIcon from '$lib/components/icons/cpu.svelte';
import MicIcon from '$lib/components/icons/mic.svelte';
import PlugIcon from '$lib/components/icons/plug.svelte';
import RefreshCwIcon from '$lib/components/icons/refresh-cw.svelte';
import SearchIcon from '$lib/components/icons/search.svelte';
import MessageSquareIcon from '$lib/components/icons/message-square.svelte';
import StickyNoteIcon from '$lib/components/icons/sticky-note.svelte';

export interface ProductAnchor {
	id: string;
	label: string;
	icon: Component;
}

export interface BentoFeature {
	id: string;
	kicker: string;
	title: string;
	body: string;
	part: PartName;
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
	title: 'Open-Source Local-First Workspace & Plugins · Noura',
	description:
		'The open Markdown workspace for your life or company. Starts with notes and six built-in plugins, then grows with WebAssembly plugins, AI, Orbs, and encrypted sync.',
	eyebrow: 'Noura desktop',
	heading: ['A tiny Rust core.', 'Everything else is a plugin.'],
	intro:
		'Keep your personal second brain or company knowledge in one open, MIT-licensed folder of plain Markdown files. Everything beyond files and the Markdown editor is a plugin. Tasks, Projects, Calendar, AI, Dictation, and Transcription ship built in as your starting point, and new plugins can add whatever else you need.',
	primaryCta: 'Download Noura',
	secondaryCta: 'See sync plans',
	heroAlt:
		'Noura desktop showing a Markdown note open beside the workspace file sidebar',
	anchorsLabel: 'Jump to section',
	anchors: [
		{ id: 'notes', label: 'Notes & files', icon: StickyNoteIcon },
		{ id: 'tasks', label: 'Tasks & projects', icon: CheckSquareIcon },
		{ id: 'calendar', label: 'Calendar', icon: CalendarIcon },
		{ id: 'search', label: 'Search', icon: SearchIcon },
		{ id: 'ai', label: 'AI & Orbs', icon: MessageSquareIcon },
		{ id: 'speech', label: 'Voice', icon: MicIcon },
		{ id: 'plugins', label: 'Plugins & MCP', icon: PlugIcon },
		{ id: 'sync', label: 'Sync', icon: RefreshCwIcon },
	],
	bentoLead: [
		'Files and editor at the core.',
		'Six built-in plugins to start.',
	],
	bentoCards: [
		{
			id: 'notes',
			kicker: 'Core · Editor & files',
			title: 'Markdown notes beside PDFs and images',
			body: 'Open reference PDFs and images in tabs next to your Markdown editor. Links stay intact when you move or rename files, and external edits reload safely.',
			part: 'file-tree',
			chips: ['Plain Markdown', 'PDFs & images'],
		},
		{
			id: 'tasks',
			kicker: 'Built-in plugin · Tasks & projects',
			title: 'Action items linked to the note that created them',
			body: 'Capture tasks with priorities and due dates, and track progress on project boards. Each task and project saves as its own readable Markdown file.',
			part: 'task-rows',
			chips: ['Tasks', 'Project boards'],
		},
		{
			id: 'calendar',
			kicker: 'Built-in plugin · Calendar',
			title: 'Events and due tasks on the same grid',
			body: 'Switch between month, week, and day views to plan around scheduled events and upcoming task deadlines offline on macOS, Windows, and Linux.',
			part: 'calendar-day',
			chips: ['Month / Week / Day', 'Offline'],
		},
		{
			id: 'search',
			kicker: 'Core · Search',
			title: 'Instant workspace search',
			body: 'Find any note, task, or project by filename or a phrase inside it, offline and right from your keyboard.',
			part: 'palette',
			chips: ['Full-text search', 'Offline'],
		},
	],
	flowKicker: 'How it works',
	flowHeading: ['One open Markdown folder', 'for your life or company.'],
	flowIntro:
		'Start with notes alongside the six built-in plugins for tasks, projects, calendar, AI, dictation, and transcription. Everything lives as plain Markdown in one folder you own, and any plugin you add works on the exact same files.',
	flowSteps: [
		{
			id: 'flow-files',
			kicker: '01 · Capture',
			title: 'Start with a normal folder on disk',
			body: 'Pick any folder on your computer. Edit files inside Noura or open them in Git, Finder, or another text editor; durable bytes hit disk before Noura reports a save.',
			screen: 'files',
			alt: 'The Website relaunch note open in Noura beside the sidebar folder tree',
		},
		{
			id: 'flow-tasks',
			kicker: '02 · Plan',
			title: 'Turn open questions into tracked tasks',
			body: 'Group tasks by due date or project stage and inspect details in a side pane while the project list stays open.',
			screen: 'tasks',
			alt: 'Spring launch project tasks grouped by due date with a detail pane beside them',
		},
		{
			id: 'flow-calendar',
			kicker: '03 · Schedule',
			title: 'See deadlines beside your meetings',
			body: 'Tasks with due dates appear right on your month, week, and day calendar alongside events so you spot overloaded days early.',
			screen: 'calendar',
			alt: 'Noura calendar month view displaying scheduled events and tasks due on each date',
		},
		{
			id: 'flow-ai',
			kicker: '04 · Delegate',
			title: 'Ask your AI provider to read notes and create tasks',
			body: 'Chat inside the workspace using your own API key, local Ollama models, or ChatGPT Plus or Pro. Web search needs no key and lists its sources in each answer.',
			screen: 'ai',
			alt: 'An AI chat in Noura turning open questions from a note into a scheduled task',
		},
	],
	aiKicker: 'AI, Orbs & Voice',
	aiHeading: ['Everything is Markdown.', 'AI manages the whole folder.'],
	aiIntro:
		'AI models read and write Markdown natively. Since your entire second brain or company workspace lives as plain Markdown in one folder, AI can create and assign tasks, write documentation, update projects, and save things you want it to remember. Orbs automate recurring routines or build new plugins, while speech stays local on your machine.',
	aiCards: [
		{
			id: 'ai',
			icon: MessageSquareIcon,
			label: 'AI chat',
			title: 'Manage your Markdown folder with any AI',
			body: 'Since every note, task, and project is plain Markdown, AI can create and assign tasks, write docs, and save things to remember straight into your folder. Connect keys for 300+ providers, including OpenAI, Anthropic, Google Gemini, Groq, DeepSeek, xAI and Mistral, run Ollama locally, or Continue with ChatGPT (Plus or Pro plan).',
			facts: [
				'Chat history saves as Markdown; API keys stay in your OS credential store.',
				'New chats start in Auto; turn on Ask to confirm every change.',
				'Web search needs no key and shows its sources.',
			],
		},
		{
			id: 'orbs',
			icon: CpuIcon,
			label: 'Orbs',
			title: 'Routines and new plugins, stored as files',
			body: 'Describe an Orb in a workspace file to run routines from Orbs Home, on a schedule like weekdays at 8:30, or after a meeting ends. Orbs can also help you customize Noura by building new plugins for your folder. Each file lists the exact tools an Orb may call.',
			facts: [
				'Inspect, edit, or version every Orb alongside your notes.',
				'Workspace text goes to the AI provider you selected.',
				'Undo run reverses the files a run changed.',
			],
		},
		{
			id: 'speech',
			icon: MicIcon,
			label: 'Dictation & transcription',
			title: 'On-device speech for notes and calls',
			body: 'Download speech-to-text models onto your computer to dictate into Noura, paste dictated text into other apps, and transcribe microphone plus system audio.',
			facts: [
				'Audio capture stays on your machine with local models.',
				'Enable Dictation and Transcription per workspace in Plugins.',
			],
		},
	],
	platformKicker: 'Open platform',
	platformHeading: ['Extend in WebAssembly.', 'Sync with zero knowledge.'],
	platformIntro:
		'The desktop app and the sync server ship under the MIT license. Pick a layer below to inspect how plugins, MCP, and encrypted sync fit together.',
	platformTabs: [
		{
			id: 'plugins',
			label: 'WebAssembly plugins',
			icon: PlugIcon,
			kicker: 'Wasmtime sandbox',
			title: 'Toggle first-party and custom plugins per workspace',
			body: 'Tasks, Projects, Calendar, AI, Dictation, and Transcription are the six plugins Noura ships built in today. Every plugin runs in Wasmtime with permissions you approve and saves its data as plain Markdown. Add Pomodoro timers, team chat, calls, or custom company tools in the same folder.',
			steps: [
				{
					title: 'Enable per workspace',
					detail:
						'Open Settings > Plugins to turn modules on for one folder and off for another.',
				},
				{
					title: 'Turn off with no data loss',
					detail:
						'Hiding a plugin leaves its Markdown files intact in your folder.',
				},
				{
					title: 'Build your own',
					detail:
						'Write plugins in TypeScript or Rust against the WIT interface, install community plugins from a folder or GitHub, or ask an Orb to help build one for your workspace.',
				},
			],
			part: 'plugins',
			link: { label: 'Read the plugin guide', target: 'pluginsDocs' },
		},
		{
			id: 'mcp',
			label: 'MCP server',
			icon: CodeIcon,
			kicker: 'Model Context Protocol',
			title: 'Connect external AI assistants to your local folder',
			body: 'Copy the MCP config from Noura settings to let external tools read and update notes and tasks. The MCP server calls the same Rust services as the desktop app.',
			steps: [
				{
					title: 'One Rust core',
					detail:
						'Path validation, frontmatter parsing, and atomic disk writes share a single implementation.',
				},
				{
					title: 'No cloud database',
					detail:
						'External agents read your workspace folder on disk and trigger live reloads in Noura.',
				},
				{
					title: 'Explicit trust boundary',
					detail:
						'MCP tools run without per-call prompts, so connect tools you trust.',
				},
			],
			part: 'mcp',
		},
		{
			id: 'sync',
			label: 'Encrypted sync',
			icon: RefreshCwIcon,
			kicker: 'End-to-end encrypted',
			title: 'Sync across devices or self-host the MIT server',
			body: 'Local workspaces need no account. Turn on encrypted sync to keep workspaces updated across macOS, Windows, and Linux and invite up to 20 members.',
			steps: [
				{
					title: 'Encrypted before upload',
					detail:
						'Your devices encrypt each file on disk; keys stay on member devices.',
				},
				{
					title: 'Start free, scale when needed',
					detail:
						'Free sync includes 1 workspace, 100 MB, unlimited devices, and 4 members. Standard ($4/mo yearly) and Plus ($8/mo yearly) add up to 100 GB and 20 members.',
				},
				{
					title: 'Self-host on SQLite or PostgreSQL',
					detail:
						'Run the open-source sync server on your own machine under the MIT license.',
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
	matrixHeading: ['Shipped in Noura today.', 'No waitlist features.'],
	matrixGroups: [
		{
			heading: 'Knowledge',
			items: [
				{
					name: 'Markdown editor',
					detail: 'Plain Markdown notes you can open in any editor.',
					slug: 'notes',
				},
				{
					name: 'PDF & image tabs',
					detail: 'Read PDFs and images beside your notes.',
					slug: 'files',
				},
				{
					name: 'External file watching',
					detail: 'Edit files in other tools and review overlapping changes.',
					slug: 'files',
				},
				{
					name: 'Full-text search',
					detail: 'Instant command palette across filenames, notes, and tasks.',
					slug: 'search',
				},
			],
		},
		{
			heading: 'Planning',
			items: [
				{
					name: 'Tasks',
					detail: 'Priorities, due dates, and source note links.',
					slug: 'tasks',
				},
				{
					name: 'Project boards',
					detail: 'Track stages and deliverables across linked files.',
					slug: 'projects',
				},
				{
					name: 'Calendar views',
					detail: 'Month, week, and day views with events and due tasks.',
					slug: 'calendar',
				},
				{
					name: 'Per-workspace plugins',
					detail: 'Enable only the modules each folder needs.',
					slug: 'plugins',
				},
			],
		},
		{
			heading: 'AI & voice',
			items: [
				{
					name: 'Multi-provider chat',
					detail: '300+ cloud providers, Ollama, or ChatGPT Plus or Pro.',
					slug: 'ai',
				},
				{
					name: 'Orbs',
					detail:
						'File-defined agents for routines, meeting follow-ups, and new plugins.',
					slug: 'orbs',
				},
				{
					name: 'On-device dictation',
					detail: 'Local speech-to-text into Noura or other desktop apps.',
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
			heading: 'Platform & sync',
			items: [
				{
					name: 'Wasmtime sandbox',
					detail: 'Capability-checked plugins written in TypeScript or Rust.',
					slug: 'plugins',
				},
				{
					name: 'MCP server',
					detail: 'Expose notes and tasks to external AI assistants.',
					slug: 'mcp',
				},
				{
					name: 'Encrypted sync',
					detail: 'Zero-knowledge sync for up to 20 members per workspace.',
					slug: 'sync',
				},
				{
					name: 'MIT license',
					detail: 'Inspect the source or self-host the sync server.',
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
				'Yes. Install the desktop app on macOS, Windows, or Linux and point it at a local folder. You need an account only if you turn on hosted sync.',
		},
		{
			question: 'What happens to my files if I stop using Noura?',
			answer:
				'Your notes, tasks, projects, and chat logs stay as ordinary Markdown files in the folder you chose. Open them in any text editor or back them up with Git.',
		},
		{
			question: 'Can I turn off AI, speech, or project boards?',
			answer:
				'Yes. Open Settings > Plugins and switch off any first-party plugin per workspace. Turning a plugin off hides its UI and keeps its existing files on disk.',
		},
		{
			question: 'Can Noura do more than the six built-in plugins?',
			answer:
				'Yes. Tasks, Projects, Calendar, AI, Dictation, and Transcription ship built in as a starting point. Everything beyond files and the Markdown editor uses the same WebAssembly plugin interface, so you can add Pomodoro timers, team chat, calls, or custom company tools stored as Markdown. Install community plugins, write your own in TypeScript or Rust, or ask an Orb to help build one.',
		},
		{
			question: 'Where do my AI API keys live?',
			answer:
				'Noura saves provider keys in your operating system credential store. Keys are never written into workspace files, local caches, or sync backups.',
		},
	],
	ctaHeading: ['Start with a folder.', 'Add plugins as you need them.'],
	ctaBody:
		'Download Noura free for macOS, Windows, or Linux. Local workspaces need no account.',
	ctaDownload: 'Download Noura',
	ctaSolutions: 'Explore solutions',
	ctaPricing: 'View pricing',
};

const fr: ProductCopy = {
	title: 'Produit : espace local modulaire et extensions · Noura',
	description:
		'L’espace Markdown libre pour votre vie personnelle ou votre entreprise. Notes, six extensions intégrées, extensions WebAssembly, IA, Orbs et synchro chiffrée.',
	eyebrow: 'Noura bureau',
	heading: ['Un noyau Rust léger.', 'Tout le reste est une extension.'],
	intro:
		'Gardez votre second cerveau ou les connaissances de votre entreprise dans un dossier ouvert de fichiers Markdown, sous licence MIT. Tout ce qui va au-delà des fichiers et de l’éditeur Markdown est une extension. Tâches, Projets, Calendrier, IA, Dictée et Transcription sont inclus au départ, et d’autres extensions peuvent ajouter tout ce dont vous avez besoin.',
	primaryCta: 'Télécharger Noura',
	secondaryCta: 'Voir les tarifs',
	heroAlt:
		'Noura affichant une note Markdown ouverte à côté de l’arborescence des dossiers',
	anchorsLabel: 'Aller à une section',
	anchors: [
		{ id: 'notes', label: 'Notes et fichiers', icon: StickyNoteIcon },
		{ id: 'tasks', label: 'Tâches et projets', icon: CheckSquareIcon },
		{ id: 'calendar', label: 'Calendrier', icon: CalendarIcon },
		{ id: 'search', label: 'Recherche', icon: SearchIcon },
		{ id: 'ai', label: 'IA et Orbs', icon: MessageSquareIcon },
		{ id: 'speech', label: 'Voix', icon: MicIcon },
		{ id: 'plugins', label: 'Extensions et MCP', icon: PlugIcon },
		{ id: 'sync', label: 'Synchro', icon: RefreshCwIcon },
	],
	bentoLead: [
		'Fichiers et éditeur au cœur.',
		'Six extensions intégrées au départ.',
	],
	bentoCards: [
		{
			id: 'notes',
			kicker: 'Cœur · Éditeur et fichiers',
			title: 'Notes Markdown à côté de vos PDF et images',
			body: 'Ouvrez vos PDF et images de référence dans des onglets voisins de l’éditeur Markdown. Vos liens restent intacts malgré les déplacements et les modifications externes se rechargent proprement.',
			part: 'file-tree',
			chips: ['Markdown simple', 'PDF et images'],
		},
		{
			id: 'tasks',
			kicker: 'Extension intégrée · Tâches et projets',
			title: 'Suivis reliés à la note d’origine',
			body: 'Créez des tâches avec priorités et échéances, puis suivez l’avancement sur des tableaux de projet. Chaque tâche et chaque projet s’enregistre comme un fichier Markdown lisible.',
			part: 'task-rows',
			chips: ['Tâches', 'Tableaux de projet'],
		},
		{
			id: 'calendar',
			kicker: 'Extension intégrée · Calendrier',
			title: 'Événements et échéances sur la même grille',
			body: 'Passez du mois à la semaine ou au jour pour planifier vos rendez-vous et vos tâches dues, hors ligne sur macOS, Windows et Linux.',
			part: 'calendar-day',
			chips: ['Mois / Semaine / Jour', 'Hors ligne'],
		},
		{
			id: 'search',
			kicker: 'Cœur · Recherche',
			title: 'Recherche instantanée',
			body: 'Retrouvez une note, une tâche ou un projet par son nom ou un passage du texte, hors ligne et depuis votre clavier.',
			part: 'palette',
			chips: ['Plein texte', 'Hors ligne'],
		},
	],
	flowKicker: 'Fonctionnement',
	flowHeading: [
		'Un dossier Markdown ouvert',
		'pour votre vie ou votre entreprise.',
	],
	flowIntro:
		'Démarrez avec vos notes et les six extensions intégrées pour les tâches, projets, calendrier, IA, dictée et transcription. Tout vit en Markdown simple dans un dossier qui vous appartient, et chaque nouvelle extension travaille sur les mêmes fichiers.',
	flowSteps: [
		{
			id: 'flow-files',
			kicker: '01 · Capturer',
			title: 'Partez d’un dossier ordinaire sur votre disque',
			body: 'Choisissez n’importe quel dossier. Modifiez vos fichiers dans Noura ou dans Git, le Finder ou un autre éditeur : chaque écriture atteint le disque avant que Noura confirme la sauvegarde.',
			screen: 'files',
			alt: 'Note ouverte dans l’éditeur Markdown de Noura à côté des dossiers de la barre latérale',
		},
		{
			id: 'flow-tasks',
			kicker: '02 · Planifier',
			title: 'Transformez vos questions ouvertes en tâches',
			body: 'Regroupez les tâches par date d’échéance ou par étape et consultez le détail dans un panneau latéral pendant que le projet reste affiché.',
			screen: 'tasks',
			alt: 'Tâches de projet groupées par date d’échéance dans Noura avec panneau de détail ouvert',
		},
		{
			id: 'flow-calendar',
			kicker: '03 · Organiser',
			title: 'Voyez vos remises à côté de vos réunions',
			body: 'Les tâches assorties d’une échéance apparaissent dans les vues mois, semaine et jour avec vos événements pour repérer les journées chargées.',
			screen: 'calendar',
			alt: 'Vue mensuelle du calendrier Noura présentant événements et tâches dues',
		},
		{
			id: 'flow-ai',
			kicker: '04 · Déléguer',
			title: 'Demandez à votre IA de lire vos notes et créer des tâches',
			body: 'Discutez dans l’espace avec votre propre clé API, des modèles Ollama locaux ou ChatGPT Plus ou Pro. La recherche web ne demande aucune clé et cite ses sources dans chaque réponse.',
			screen: 'ai',
			alt: 'Clavardage IA dans Noura transformant des questions d’une note en tâche planifiée',
		},
	],
	aiKicker: 'IA, Orbs et voix',
	aiHeading: ['Tout est en Markdown.', 'L’IA gère tout le dossier.'],
	aiIntro:
		'Les modèles d’IA lisent et écrivent naturellement le Markdown. Comme tout votre second cerveau ou espace d’entreprise vit en Markdown dans un seul dossier, l’IA peut créer et assigner des tâches, rédiger de la documentation, mettre à jour vos projets et enregistrer ce que vous voulez qu’elle retienne. Les Orbs automatisent vos routines ou créent de nouvelles extensions, et la voix reste sur votre appareil.',
	aiCards: [
		{
			id: 'ai',
			icon: MessageSquareIcon,
			label: 'Clavardage IA',
			title: 'Gérez votre dossier Markdown avec votre IA',
			body: 'Comme chaque note, tâche et projet est en Markdown, l’IA peut créer et assigner des tâches, rédiger la documentation et enregistrer ce qu’elle doit retenir directement dans votre dossier. Branchez plus de 300 fournisseurs, dont OpenAI, Anthropic, Google Gemini, Groq, DeepSeek, xAI et Mistral, Ollama en local ou Continuer avec ChatGPT (forfait Plus ou Pro).',
			facts: [
				'L’historique s’enregistre en Markdown; vos clés API restent dans le trousseau du système.',
				'Les nouveaux clavardages démarrent en mode Auto; activez Ask pour confirmer chaque modification.',
				'La recherche web ne demande aucune clé et affiche ses sources.',
			],
		},
		{
			id: 'orbs',
			icon: CpuIcon,
			label: 'Orbs',
			title: 'Routines et nouvelles extensions en fichiers',
			body: 'Décrivez un Orb dans un fichier de l’espace pour lancer une routine depuis l’accueil des Orbs, selon un horaire comme les matins de semaine à 8\u00a0h\u00a030 ou à la fin d’une réunion. Les Orbs peuvent aussi vous aider à personnaliser Noura en créant de nouvelles extensions pour votre dossier. Chaque fichier précise les outils autorisés.',
			facts: [
				'Relisez, modifiez ou versionnez chaque Orb avec vos notes.',
				'Le texte de l’espace est transmis au fournisseur que vous choisissez.',
				'L’option Undo run rétablit les fichiers qu’une exécution a modifiés.',
			],
		},
		{
			id: 'speech',
			icon: MicIcon,
			label: 'Dictée et transcription',
			title: 'Reconnaissance vocale locale pour notes et appels',
			body: 'Téléchargez des modèles vocaux sur votre ordinateur pour dicter dans Noura, coller le texte dicté dans d’autres applications et transcrire micro et audio système.',
			facts: [
				'La capture audio reste sur votre machine avec des modèles locaux.',
				'Activez Dictée et Transcription espace par espace dans Extensions.',
			],
		},
	],
	platformKicker: 'Plateforme ouverte',
	platformHeading: [
		'Étendez en WebAssembly.',
		'Synchronisez à connaissance nulle.',
	],
	platformIntro:
		'Noura publie l’application de bureau et le serveur de synchronisation sous licence MIT. Choisissez un volet ci-dessous pour voir comment fonctionnent les extensions, MCP et la synchro chiffrée.',
	platformTabs: [
		{
			id: 'plugins',
			label: 'Extensions WebAssembly',
			icon: PlugIcon,
			kicker: 'Bac à sable Wasmtime',
			title: 'Activez des extensions officielles ou maison par espace',
			body: 'Tâches, Projets, Calendrier, IA, Dictée et Transcription sont les six extensions intégrées livrées dans Noura aujourd’hui. Chaque extension tourne dans Wasmtime selon les permissions que vous approuvez et enregistre ses données en Markdown. Ajoutez des minuteurs Pomodoro, un clavardage d’équipe, des appels ou des outils internes dans le même dossier.',
			steps: [
				{
					title: 'Activer par espace',
					detail:
						'Ouvrez Paramètres > Extensions pour choisir les modules propres à chaque dossier.',
				},
				{
					title: 'Désactiver sans perte',
					detail:
						'Masquer une extension laisse tous ses fichiers Markdown en place sur le disque.',
				},
				{
					title: 'Créer les vôtres',
					detail:
						'Écrivez vos extensions en TypeScript ou Rust selon l’interface WIT, installez celles de la communauté depuis un dossier ou GitHub, ou demandez à un Orb d’en bâtir une pour votre espace.',
				},
			],
			part: 'plugins',
			link: { label: 'Lire le guide des extensions', target: 'pluginsDocs' },
		},
		{
			id: 'mcp',
			label: 'Serveur MCP',
			icon: CodeIcon,
			kicker: 'Model Context Protocol',
			title: 'Reliez vos assistants IA externes à votre dossier local',
			body: 'Copiez la configuration MCP depuis les paramètres de Noura pour laisser des outils externes lire et mettre à jour notes et tâches. Le serveur MCP appelle les mêmes services Rust que l’application.',
			steps: [
				{
					title: 'Un seul noyau Rust',
					detail:
						'Validation des chemins, analyse des métadonnées et écritures atomiques reposent sur le même code.',
				},
				{
					title: 'Aucune base infonuagique',
					detail:
						'Les agents externes lisent votre dossier sur disque et Noura recharge les changements.',
				},
				{
					title: 'Périmètre de confiance clair',
					detail:
						'Les outils MCP agissent sans confirmation à chaque appel : connectez des outils de confiance.',
				},
			],
			part: 'mcp',
		},
		{
			id: 'sync',
			label: 'Synchro chiffrée',
			icon: RefreshCwIcon,
			kicker: 'Chiffrement de bout en bout',
			title: 'Synchronisez vos appareils ou auto-hébergez le serveur MIT',
			body: 'Les espaces locaux fonctionnent sans compte. Activez la synchronisation chiffrée pour garder vos espaces à jour sur macOS, Windows et Linux et inviter jusqu’à 20 membres.',
			steps: [
				{
					title: 'Chiffré avant l’envoi',
					detail:
						'Vos appareils chiffrent chaque fichier en local ; les clés demeurent sur les appareils des membres.',
				},
				{
					title: 'Gratuit pour démarrer, évolutif au besoin',
					detail:
						'Gratuit couvre 1 espace, 100\u00a0Mo, appareils illimités et 4 membres. Standard (4\u00a0$ US/mois annuel) et Plus (8\u00a0$ US/mois annuel) montent jusqu’à 100\u00a0Go et 20 membres.',
				},
				{
					title: 'Auto-hébergement sur SQLite ou PostgreSQL',
					detail:
						'Déployez le serveur libre sur votre propre machine sous licence MIT.',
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
		'Aucune promesse sur liste d’attente.',
	],
	matrixGroups: [
		{
			heading: 'Connaissances',
			items: [
				{
					name: 'Éditeur Markdown',
					detail: 'Notes Markdown simples lisibles dans tout éditeur.',
					slug: 'notes',
				},
				{
					name: 'Onglets PDF et images',
					detail: 'Lisez vos PDF et images à côté de vos notes.',
					slug: 'files',
				},
				{
					name: 'Édition externe',
					detail: 'Modifiez vos fichiers ailleurs et révisez les conflits.',
					slug: 'files',
				},
				{
					name: 'Recherche plein texte',
					detail:
						'Palette instantanée sur les noms de fichiers, notes et tâches.',
					slug: 'search',
				},
			],
		},
		{
			heading: 'Planification',
			items: [
				{
					name: 'Tâches',
					detail: 'Priorités, échéances et liens vers la note source.',
					slug: 'tasks',
				},
				{
					name: 'Tableaux de projet',
					detail: 'Suivez étapes et livrables sur vos fichiers liés.',
					slug: 'projects',
				},
				{
					name: 'Vues calendrier',
					detail: 'Mois, semaine et jour avec événements et tâches dues.',
					slug: 'calendar',
				},
				{
					name: 'Extensions par espace',
					detail: 'Activez les seuls modules utiles à chaque dossier.',
					slug: 'plugins',
				},
			],
		},
		{
			heading: 'IA et voix',
			items: [
				{
					name: 'Clavardage multi-fournisseurs',
					detail: 'Plus de 300 fournisseurs, Ollama ou ChatGPT Plus ou Pro.',
					slug: 'ai',
				},
				{
					name: 'Orbs',
					detail:
						'Agents par fichier pour vos routines, suivis et nouvelles extensions.',
					slug: 'orbs',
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
			heading: 'Plateforme et synchro',
			items: [
				{
					name: 'Bac à sable Wasmtime',
					detail: 'Extensions à permissions vérifiées en TypeScript ou Rust.',
					slug: 'plugins',
				},
				{
					name: 'Serveur MCP',
					detail: 'Ouvrez notes et tâches à vos assistants IA externes.',
					slug: 'mcp',
				},
				{
					name: 'Synchro chiffrée',
					detail: 'Synchronisation à connaissance nulle jusqu’à 20 membres.',
					slug: 'sync',
				},
				{
					name: 'Licence MIT',
					detail: 'Consultez le code source ou auto-hébergez le serveur.',
					slug: 'sync',
				},
			],
		},
	],
	faqKicker: 'Questions',
	faqHeading: 'L’essentiel avant d’installer.',
	faqs: [
		{
			question: 'Noura fonctionne-t-il sans compte ni connexion Internet ?',
			answer:
				'Oui. Installez l’application sur macOS, Windows ou Linux et ouvrez un dossier local. Un compte sert uniquement si vous activez la synchronisation hébergée.',
		},
		{
			question: 'Qu’arrive-t-il à mes fichiers si j’arrête d’utiliser Noura ?',
			answer:
				'Vos notes, tâches, projets et historiques de clavardage restent des fichiers Markdown ordinaires dans votre dossier. Vous pouvez les ouvrir dans n’importe quel éditeur ou les sauvegarder avec Git.',
		},
		{
			question: 'Puis-je désactiver l’IA, la voix ou les tableaux de projet ?',
			answer:
				'Oui. Ouvrez Paramètres > Extensions et désactivez n’importe quelle extension officielle par espace. Son interface disparaît et ses fichiers restent intacts sur le disque.',
		},
		{
			question: 'Noura peut-il aller au-delà des six extensions intégrées ?',
			answer:
				'Oui. Tâches, Projets, Calendrier, IA, Dictée et Transcription sont inclus au départ. Tout ce qui va au-delà des fichiers et de l’éditeur Markdown passe par la même interface WebAssembly, ce qui permet d’ajouter des minuteurs Pomodoro, un clavardage d’équipe, des appels ou des outils d’entreprise enregistrés en Markdown. Installez des extensions de la communauté, écrivez les vôtres en TypeScript ou Rust, ou demandez à un Orb d’en créer une.',
		},
		{
			question: 'Où sont conservées mes clés API d’IA ?',
			answer:
				'Noura enregistre vos clés dans le trousseau de votre système d’exploitation. Elles ne sont jamais écrites dans les fichiers de l’espace, les caches locaux ni les sauvegardes de synchronisation.',
		},
	],
	ctaHeading: [
		'Commencez avec un dossier.',
		'Ajoutez des extensions au besoin.',
	],
	ctaBody:
		'Téléchargez Noura gratuitement sur macOS, Windows ou Linux. Aucun compte requis en local.',
	ctaDownload: 'Télécharger Noura',
	ctaSolutions: 'Voir les solutions',
	ctaPricing: 'Voir les tarifs',
};

export const productCopy: Record<Locale, ProductCopy> = { en, fr };
