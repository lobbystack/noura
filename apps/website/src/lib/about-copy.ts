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
			'Why we are building Noura: an open-source, local-first desktop workspace built from plugins so everyday people and their AI can share one folder they own.',
		heroHeading: ['Why we’re building', 'Noura.'],
		heroIntro:
			'Everyday productivity tools force a frustrating tradeoff between simplicity, flexibility, and owning your data. We are building one calm, open-source desktop workspace where you keep all three.',
		storyHeading: ['Software shouldn’t', 'make you choose.'],
		storyParagraphs: [
			'Simple note apps let you open a blank page and write right away, yet you quickly outgrow them the moment you need tasks, project boards, a calendar, or voice notes.',
			'All-in-one suites promise everything under one roof, yet wrap simple work inside nested blocks and database views that take weeks to learn, then hold your work inside a proprietary cloud.',
			'Most people end up stitching five or six separate apps together: one for notes, one for tasks, one for project boards, one for a calendar, one for dictation, and another for meeting recordings. Your context splinters across closed tabs, and AI can only see a sliver at a time.',
			'Developer harnesses proved that building software out of composable plugins solves that rigidity. Noura brings that same modular foundation into an approachable desktop app for everyday work, backed by plain Markdown files on your own computer.',
		],
		principlesHeading: ['Six beliefs', 'behind every decision.'],
		principlesIntro:
			'Noura starts simple on day one and adapts per folder as your work changes, without locking you into our cloud or our way of working.',
		principles: [
			{
				title: 'Simple as notes on day one',
				body: 'Open a folder and start writing in a clean visual Markdown editor immediately. No database schemas or block layouts to learn before you get work done.',
				icon: FileTextIcon,
			},
			{
				title: 'Strong defaults, nothing forced',
				body: 'Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI come ready out of the box. Turn off anything a folder does not need, or swap it out.',
				icon: SlidersHorizontalIcon,
			},
			{
				title: 'Built from plugins for everyone',
				body: 'Files, search, and the editor form a tiny Rust core. Every built-in workflow runs as a WebAssembly plugin on the same permission boundary as third-party plugins.',
				icon: PuzzleIcon,
			},
			{
				title: 'One folder instead of scattered apps',
				body: 'Keep notes, tasks, boards, deadlines, voice dictation, and call transcripts in one place so you and your AI work from the same full context.',
				icon: FolderOpenIcon,
			},
			{
				title: 'Files that outlive the app',
				body: 'Every note, task, project, and chat stays an ordinary Markdown file in a folder you choose. Back it up, move it, or open it in any other editor offline.',
				icon: HardDriveIcon,
			},
			{
				title: 'MIT open source and sustainable',
				body: 'Both the desktop app and the optional encrypted sync server are open source under the MIT license. Optional sync funds development while the app stays free.',
				icon: Code2Icon,
			},
		],
		aiHeading: ['Built for humans and AI', 'to share the same room.'],
		aiIntro:
			'When your files live in one open folder and every workflow is a plugin, AI stops being a disconnected chat window pasted on top of your tools.',
		aiRules: [
			{
				title: 'You and your AI share the same tools',
				body: 'Turn on Tasks, Calendar, or Transcription for a folder, and both your sidebar and your AI gain those capabilities right away. Switch a plugin off and both step back cleanly.',
			},
			{
				title: 'Clear permissions at every step',
				body: 'In chat, Noura asks before the AI deletes a file, steps outside the task’s scope, or acts on a new site; turn on Ask to confirm every change. Scheduled Orbs can only call the tools listed in their file, and provider keys stay in your operating system’s credential store.',
			},
			{
				title: 'Your choice of models, or none at all',
				body: 'Connect keys for 300+ providers, run local models offline through Ollama, sign in with ChatGPT Plus or Pro, or turn AI off completely for sensitive folders.',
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
			'Pourquoi nous bâtissons Noura : un espace de travail libre et local assemblé à partir d’extensions pour que vous et votre IA partagiez un même dossier à vous.',
		heroHeading: ['Pourquoi nous bâtissons', 'Noura.'],
		heroIntro:
			'Les outils du quotidien obligent souvent à choisir entre simplicité, souplesse et propriété de vos fichiers. Nous bâtissons un espace de travail libre où vous gardez les trois.',
		storyHeading: ['Vos outils ne devraient pas', 'vous forcer à choisir.'],
		storyParagraphs: [
			'Les applications de notes simples permettent d’écrire tout de suite, mais montrent vite leurs limites dès qu’il faut suivre des tâches, des tableaux de projet, un calendrier ou des notes vocales.',
			'Les suites tout-en-un réunissent ces fonctions, mais les enferment dans des structures de blocs et de bases de données longues à maîtriser, puis gardent votre travail dans un nuage propriétaire.',
			'On finit souvent par jongler entre cinq ou six applications isolées : une pour les notes, une pour les tâches, une pour les projets, une pour le calendrier, une pour la dictée et une autre pour les comptes rendus de réunions. Le contexte se fragmente, et l’IA n’en voit qu’une infime partie.',
			'Les environnements modulaires destinés aux développeurs ont montré qu’une architecture entièrement bâtie sur des extensions règle cette rigidité. Noura apporte cette même modularité dans une application de bureau simple pour le travail de tous les jours, sur des fichiers Markdown ordinaires.',
		],
		principlesHeading: ['Six principes', 'derrière chaque choix.'],
		principlesIntro:
			'Noura reste simple dès le premier jour et s’adapte par dossier au fil de vos besoins, sans vous enfermer dans notre nuage ni dans une méthode imposée.',
		principles: [
			{
				title: 'Simple comme des notes dès le premier jour',
				body: 'Ouvrez un dossier et écrivez immédiatement dans un éditeur Markdown visuel et épuré. Aucune base de données ni hiérarchie de blocs à configurer avant de travailler.',
				icon: FileTextIcon,
			},
			{
				title: 'Des réglages prêts à l’emploi, jamais imposés',
				body: 'Tâches, Projets, Calendrier, Dictée, Transcription et IA fonctionnent dès l’installation. Désactivez ou remplacez ce dont un dossier n’a pas besoin.',
				icon: SlidersHorizontalIcon,
			},
			{
				title: 'Bâti sur des extensions pour tout le monde',
				body: 'Les fichiers, la recherche et l’éditeur forment un petit cœur en Rust. Chaque outil intégré tourne comme extension WebAssembly sur les mêmes permissions que les extensions tierces.',
				icon: PuzzleIcon,
			},
			{
				title: 'Un seul dossier au lieu d’outils épars',
				body: 'Réunissez notes, tâches, tableaux, échéances, dictée vocale et transcriptions dans un même dossier pour que vous et votre IA partagiez tout le contexte.',
				icon: FolderOpenIcon,
			},
			{
				title: 'Des fichiers qui survivent à l’application',
				body: 'Chaque note, tâche, projet et conversation reste un fichier Markdown ordinaire dans le dossier de votre choix. Sauvegardez-le, déplacez-le ou ouvrez-le hors ligne avec n’importe quel outil.',
				icon: HardDriveIcon,
			},
			{
				title: 'Libre sous licence MIT et pérenne',
				body: 'L’application de bureau comme le serveur de synchronisation chiffrée sont libres sous licence MIT. La synchronisation facultative finance le développement pendant que l’application reste gratuite.',
				icon: Code2Icon,
			},
		],
		aiHeading: ['Conçu pour les humains et l’IA', 'dans le même espace.'],
		aiIntro:
			'Quand vos fichiers vivent dans un dossier ouvert et que chaque flux de travail est une extension, l’IA cesse d’être une fenêtre isolée collée par-dessus vos outils.',
		aiRules: [
			{
				title: 'Vous et votre IA partagez les mêmes outils',
				body: 'Activez Tâches, Calendrier ou Transcription pour un dossier, et votre barre latérale comme votre IA disposent aussitôt de ces capacités. Désactivez une extension et les deux se retirent proprement.',
			},
			{
				title: 'Des permissions claires à chaque étape',
				body: 'Dans le clavardage, Noura demande avant que l’IA supprime un fichier, sorte du périmètre prévu ou agisse sur un nouveau site; activez le mode Ask pour confirmer chaque modification. Les Orbs planifiés n’utilisent que les outils listés dans leur fichier, et vos clés restent dans le trousseau du système.',
			},
			{
				title: 'Le modèle de votre choix, ou aucune IA',
				body: 'Branchez vos clés pour plus de 300 fournisseurs, exécutez des modèles locaux hors ligne avec Ollama, utilisez votre forfait ChatGPT Plus ou Pro, ou désactivez l’IA pour vos dossiers sensibles.',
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
