import type { Component } from 'svelte';
import type { Locale } from '$lib/i18n';

import Code2Icon from '$lib/components/icons/code-2.svelte';
import FileTextIcon from '$lib/components/icons/file-text.svelte';
import FolderOpenIcon from '$lib/components/icons/folder-open.svelte';
import HardDriveIcon from '$lib/components/icons/hard-drive.svelte';
import PuzzleIcon from '$lib/components/icons/puzzle.svelte';
import SlidersHorizontalIcon from '$lib/components/icons/sliders-horizontal.svelte';

export interface AboutPrinciple {
	title: string;
	body: string;
	icon: Component;
}

export interface AboutRule {
	title: string;
	body: string;
}

export interface AboutCopy {
	title: string;
	description: string;
	heroHeading: readonly [string, string];
	heroIntro: string;
	storyHeading: readonly [string, string];
	storyParagraphs: ReadonlyArray<string>;
	principlesHeading: readonly [string, string];
	principlesIntro: string;
	principles: ReadonlyArray<AboutPrinciple>;
	aiHeading: readonly [string, string];
	aiIntro: string;
	aiRules: ReadonlyArray<AboutRule>;
	makerHeading: string;
	makerBody: string;
	makerMeta: ReadonlyArray<{ label: string; value: string; href?: string }>;
	ctaHeading: readonly [string, string];
	ctaBody: string;
	ctaDownload: string;
	ctaProduct: string;
	ctaGithub: string;
}

export const aboutCopy: Record<Locale, AboutCopy> = {
	en: {
		title: 'About Noura: Mission & Open Workspace Vision',
		description:
			'Why we build Noura, an open-source Markdown workspace for your second brain or company where everything is a plugin and AI works directly on your files.',
		heroHeading: ['Why we’re building', 'Noura.'],
		heroIntro:
			'Closed tools lock your personal second brain and company knowledge inside proprietary clouds and fixed feature lists. We are building an open Markdown workspace where everything is a plugin and AI works directly on every file you own.',
		storyHeading: ['Software shouldn’t', 'make you choose.'],
		storyParagraphs: [
			'Closed-source apps ask you to store your personal second brain or company knowledge inside proprietary clouds and private databases. Simple note apps fall short once you need tasks, projects, or meeting transcripts. Heavy workspace suites wrap everyday work in rigid formats and keep the database on their servers.',
			'Most people and small teams end up splitting work across half a dozen disconnected tools for notes, tasks, project boards, calendars, dictation, and call recordings. Context scatters across separate accounts, and AI assistants only ever see a small piece of what is happening.',
			'Noura uses a tiny local core for files, search, and a clean Markdown editor, and builds everything else as a plugin. Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI ship ready out of the box today. Community, custom, or Orb-built plugins can expand that same app into Pomodoro timers, team chat, calls, or internal company tools that all store their data as Markdown in the same folder.',
			'Because your entire workspace is plain Markdown in one folder, and AI excels at reading and writing Markdown, AI can work directly across your second brain or your company. Ask it to create and assign tasks, update projects, write documentation, remember key details, or help you customize Noura by building a new plugin.',
		],
		principlesHeading: ['Six beliefs', 'behind every decision.'],
		principlesIntro:
			'Noura starts simple on day one and adapts per folder as your work changes, without locking you into our cloud or our way of working.',
		principles: [
			{
				title: 'Simple as notes on day one',
				body: 'Open a folder and start writing in a clean visual Markdown editor right away. Every file stays readable Markdown on your computer from the first line.',
				icon: FileTextIcon,
			},
			{
				title: 'Built-in defaults, open to any plugin',
				body: 'Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI ship ready out of the box. Turn off what a folder does not need, swap them out, or add plugins for Pomodoro timers, team chat, calls, or custom internal tools.',
				icon: SlidersHorizontalIcon,
			},
			{
				title: 'Everything beyond the core is a plugin',
				body: 'Files, search, and the editor form a tiny Rust core. Built-in tools run as WebAssembly plugins on the exact same permission boundary as third-party plugins and plugins you build with Orbs.',
				icon: PuzzleIcon,
			},
			{
				title: 'One Markdown folder for humans and AI',
				body: 'Your personal second brain or company records stay in one folder of plain Markdown files. Because AI reads and writes Markdown natively, it works across notes, tasks, projects, and plugin files directly.',
				icon: FolderOpenIcon,
			},
			{
				title: 'An open brain that outlives the app',
				body: 'Every note, task, project, chat, and plugin file stays an ordinary Markdown file in a folder you choose. Back it up, version it, or open it offline in any other editor.',
				icon: HardDriveIcon,
			},
			{
				title: 'MIT open source and sustainable',
				body: 'Both the desktop app and the optional encrypted sync server are open source under the MIT license. Optional sync funds ongoing work while the desktop app stays free.',
				icon: Code2Icon,
			},
		],
		aiHeading: ['Everything is Markdown,', 'so AI works right in your folder.'],
		aiIntro:
			'AI models excel at reading and writing Markdown. Because your personal second brain or company lives in one plain Markdown folder, AI can create and assign tasks, write documentation, update projects, save details you want it to remember, and help customize Noura by building new plugins with Orbs.',
		aiRules: [
			{
				title: 'Shared tools, plus new plugins built with Orbs',
				body: 'Turn on Tasks, Calendar, Transcription, or any custom plugin for a folder, and both your sidebar and your AI gain those tools right away. Orbs can also help you customize Noura by building new plugins that save their data as Markdown in the same folder.',
			},
			{
				title: 'Clear permissions at every step',
				body: 'In chat, Noura asks before the AI deletes a file, steps outside the task’s scope, or acts on a new site; turn on Ask to confirm every change. Orbs can only call the tools listed in their file, and provider keys stay in your operating system’s credential store.',
			},
			{
				title: 'Your choice of models, or none at all',
				body: 'Connect keys for 300+ providers, run local models offline through Ollama, sign in with ChatGPT Plus or Pro, or turn AI off completely for sensitive folders. Every model works directly with your plain Markdown files.',
			},
		],
		makerHeading: 'Independent and open by design',
		makerBody:
			'Noura is built in Québec, Canada by Lobbystack Inc. The app collects zero analytics and zero crash telemetry, and the website runs no tracking cookies. Our business model is straightforward: the desktop app is free and MIT open source, and optional end-to-end encrypted sync pays for ongoing work.',
		makerMeta: [
			{ label: 'License', value: 'MIT (app & sync server)' },
			{ label: 'Based in', value: 'Québec, Canada' },
			{ label: 'Telemetry', value: 'None in the app' },
			{
				label: 'Contact',
				value: 'hello@noura.app',
				href: 'mailto:hello@noura.app',
			},
		],
		ctaHeading: ['Start with a folder.', 'Shape it as you go.'],
		ctaBody:
			'Download Noura free for macOS, Windows, or Linux. Local workspaces work offline with no account.',
		ctaDownload: 'Download Noura',
		ctaProduct: 'Explore product',
		ctaGithub: 'View on GitHub',
	},
	fr: {
		title: 'À propos de Noura : mission et vision ouverte',
		description:
			'Pourquoi nous bâtissons Noura, un espace Markdown libre pour votre second cerveau ou votre entreprise où tout est une extension et où l’IA agit sur vos fichiers.',
		heroHeading: ['Pourquoi nous bâtissons', 'Noura.'],
		heroIntro:
			'Les outils fermés enferment votre second cerveau et le savoir de votre entreprise dans des nuages propriétaires aux fonctions figées. Nous bâtissons un espace Markdown ouvert où tout est une extension et où l’IA travaille directement sur chaque fichier qui vous appartient.',
		storyHeading: ['Vos outils ne devraient pas', 'vous forcer à choisir.'],
		storyParagraphs: [
			'Les applications fermées vous demandent de confier votre second cerveau ou le savoir de votre entreprise à des nuages propriétaires et à des bases privées. Les simples carnets de notes atteignent vite leurs limites dès qu’il faut gérer des tâches, des projets ou des transcriptions de réunions. Les suites lourdes enferment le travail courant dans des formats rigides hébergés sur leurs serveurs.',
			'La plupart des gens et des petites équipes finissent par éparpiller leur travail dans une demi-douzaine d’outils isolés pour les notes, les tâches, les tableaux de projet, le calendrier, la dictée et les comptes rendus. Le contexte se disperse dans des comptes séparés, et l’IA ne voit qu’une fraction de ce qui se passe.',
			'Noura repose sur un petit cœur local pour les fichiers, la recherche et un éditeur Markdown épuré, puis construit tout le reste en extensions. Tâches, Projets, Calendrier, Dictée, Transcription et IA sont prêts dès l’installation. Des extensions de la communauté, sur mesure ou bâties avec des Orbs peuvent étendre cette même application vers un minuteur Pomodoro, un clavardage d’équipe, des appels ou des outils internes dont les données restent en Markdown dans le même dossier.',
			'Comme tout votre espace vit en Markdown ordinaire dans un seul dossier, et que l’IA maîtrise naturellement le Markdown, elle peut travailler directement dans votre second cerveau ou votre entreprise. Demandez-lui de créer et d’assigner des tâches, de mettre à jour des projets, de rédiger de la documentation, de retenir des détails importants ou de personnaliser Noura en bâtissant une nouvelle extension.',
		],
		principlesHeading: ['Six principes', 'derrière chaque choix.'],
		principlesIntro:
			'Noura reste simple dès le premier jour et s’adapte par dossier au fil de vos besoins, sans vous enfermer dans notre nuage ni dans une méthode imposée.',
		principles: [
			{
				title: 'Simple comme des notes dès le premier jour',
				body: 'Ouvrez un dossier et écrivez aussitôt dans un éditeur Markdown visuel et épuré. Chaque fichier reste du Markdown lisible sur votre ordinateur dès la première ligne.',
				icon: FileTextIcon,
			},
			{
				title: 'Des bases prêtes à l’emploi, ouvertes à toute extension',
				body: 'Tâches, Projets, Calendrier, Dictée, Transcription et IA fonctionnent dès l’installation. Désactivez-les ou remplacez-les par dossier, ou ajoutez des extensions pour un minuteur Pomodoro, un clavardage d’équipe, des appels ou des outils internes.',
				icon: SlidersHorizontalIcon,
			},
			{
				title: 'Tout ce qui dépasse le cœur est une extension',
				body: 'Les fichiers, la recherche et l’éditeur forment un petit cœur en Rust. Les outils intégrés tournent comme extensions WebAssembly sur les mêmes permissions que les extensions tierces ou celles bâties avec des Orbs.',
				icon: PuzzleIcon,
			},
			{
				title: 'Un dossier Markdown pour les humains et l’IA',
				body: 'Votre second cerveau ou les dossiers de votre entreprise vivent en fichiers Markdown ordinaires au même endroit. Comme l’IA lit et écrit le Markdown naturellement, elle travaille directement sur vos notes, tâches, projets et fichiers d’extensions.',
				icon: FolderOpenIcon,
			},
			{
				title: 'Un cerveau ouvert qui survit à l’application',
				body: 'Chaque note, tâche, projet, conversation et fichier d’extension reste un fichier Markdown ordinaire dans le dossier de votre choix. Sauvegardez-le, versionnez-le ou ouvrez-le hors ligne dans n’importe quel éditeur.',
				icon: HardDriveIcon,
			},
			{
				title: 'Libre sous licence MIT et pérenne',
				body: 'L’application de bureau comme le serveur de synchronisation chiffrée sont libres sous licence MIT. La synchronisation facultative finance le développement pendant que l’application reste gratuite.',
				icon: Code2Icon,
			},
		],
		aiHeading: [
			'Tout est en Markdown,',
			'et l’IA agit dans tout votre dossier.',
		],
		aiIntro:
			'Les modèles d’IA lisent et écrivent le Markdown avec aisance. Comme votre second cerveau ou votre entreprise vit dans un seul dossier Markdown, l’IA peut créer et assigner des tâches, rédiger de la documentation, mettre à jour des projets, retenir ce qui compte et personnaliser Noura en bâtissant de nouvelles extensions avec des Orbs.',
		aiRules: [
			{
				title: 'Des outils partagés et de nouvelles extensions avec les Orbs',
				body: 'Activez Tâches, Calendrier, Transcription ou toute extension personnalisée pour un dossier, et votre barre latérale comme votre IA gagnent aussitôt ces outils. Les Orbs peuvent aussi personnaliser Noura en bâtissant de nouvelles extensions qui enregistrent leurs données en Markdown dans le même dossier.',
			},
			{
				title: 'Des permissions claires à chaque étape',
				body: 'Dans le clavardage, Noura demande avant que l’IA supprime un fichier, sorte du périmètre prévu ou agisse sur un nouveau site; activez le mode Ask pour confirmer chaque modification. Les Orbs n’utilisent que les outils listés dans leur fichier, et vos clés restent dans le trousseau du système.',
			},
			{
				title: 'Le modèle de votre choix, ou aucune IA',
				body: 'Branchez vos clés pour plus de 300 fournisseurs, exécutez des modèles locaux hors ligne avec Ollama, utilisez votre forfait ChatGPT Plus ou Pro, ou désactivez l’IA pour vos dossiers sensibles. Chaque modèle travaille directement sur vos fichiers Markdown.',
			},
		],
		makerHeading: 'Indépendant et ouvert par conception',
		makerBody:
			'Noura est conçu au Québec, Canada, par Lobbystack Inc. L’application ne collecte aucune télémétrie ni aucun rapport de plantage, et le site n’utilise aucun témoin de suivi. Notre modèle d’affaires est simple : l’application de bureau est gratuite et libre sous licence MIT, et la synchronisation chiffrée de bout en bout finance la suite.',
		makerMeta: [
			{ label: 'Licence', value: 'MIT (application et serveur)' },
			{ label: 'Basé au', value: 'Québec, Canada' },
			{ label: 'Télémétrie', value: 'Aucune dans l’application' },
			{
				label: 'Contact',
				value: 'hello@noura.app',
				href: 'mailto:hello@noura.app',
			},
		],
		ctaHeading: ['Commencez avec un dossier.', 'Façonnez-le au besoin.'],
		ctaBody:
			'Téléchargez Noura gratuitement sur macOS, Windows ou Linux. Les espaces locaux fonctionnent hors ligne sans compte.',
		ctaDownload: 'Télécharger Noura',
		ctaProduct: 'Explorer le produit',
		ctaGithub: 'Voir sur GitHub',
	},
};
