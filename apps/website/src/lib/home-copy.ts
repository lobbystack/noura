import type { Component } from 'svelte';
import type { PartName } from '$lib/components/AppPart.svelte';
import type { Locale } from '$lib/i18n';

import Code2Icon from '$lib/components/icons/code-2.svelte';
import EyeOffIcon from '$lib/components/icons/eye-off.svelte';
import FileTextIcon from '$lib/components/icons/file-text.svelte';
import LaptopIcon from '$lib/components/icons/laptop.svelte';
import LockIcon from '$lib/components/icons/lock.svelte';
import WifiOffIcon from '$lib/components/icons/wifi-off.svelte';

export interface HomeCopy {
	title: string;
	description: string;
	ogImageAlt: string;
	heroHeading: readonly [string, string];
	heroIntro: string;
	downloadFor: (platform: string) => string;
	downloadGeneric: string;
	starGithub: string;
	firstOpenWarn: (platform: string) => string;
	whatToDo: string;
	featuresHeading: string;
	featuresIntro: string;
	exploreProduct: string;
	solutionsLabel: string;
	features: ReadonlyArray<{
		id: string;
		label: string;
		title: string;
		body: string;
		part: PartName;
	}>;
	pluginsHeading: string;
	pluginsIntro: string;
	pluginPillars: ReadonlyArray<{ title: string; body: string }>;
	aiHeading: string;
	aiIntro: string;
	aiCards: ReadonlyArray<{
		id: 'providers' | 'orbs' | 'mcp';
		title: string;
		body: string;
		href: string;
		linkLabel: string;
	}>;
	privacyHeading: string;
	privacyIntro: string;
	proofs: ReadonlyArray<{ title: string; body: string; icon: Component }>;
	faqHeading: string;
	faqMore: string;
	faqLink: string;
	faqs: ReadonlyArray<{
		question: string;
		answer: string;
		link?: { href: string; label: string };
	}>;
	downloadHeading: string;
	downloadIntro: string;
	downloadSyncLead: string;
	downloadSyncLink: string;
	alphaNote: string;
	yourComputer: string;
	downloadBtn: string;
	signedUpdates: string;
	allReleases: string;
	buildFromSource: string;
	copy: string;
	copied: string;
	copiedSr: string;
	sourcePrereq: string;
	setupGuide: string;
}

export const homeCopy: Record<Locale, HomeCopy> = {
	en: {
		title: 'Noura: Open-Source Local-First Workspace for Notes, Tasks & AI',
		description:
			'Notes, tasks, projects, calendar, dictation, and AI in one free, MIT open-source desktop app. Noura saves your work as plain Markdown files in a folder you own.',
		ogImageAlt:
			'The Noura app with the Website relaunch note open in the Markdown editor',
		heroHeading: ['The open workspace', 'for humans and AI.'],
		heroIntro:
			'Start writing in a plain Markdown editor, then turn on Tasks, Projects, Calendar, Voice, and AI as plugins for each folder. Everything stays as ordinary files on your computer, open source under MIT.',
		downloadFor: (p) => `Download for ${p}`,
		downloadGeneric: 'Download Noura',
		starGithub: 'Star on GitHub',
		firstOpenWarn: (p) => `${p} may warn you the first time you open Noura.`,
		whatToDo: 'What to do',
		featuresHeading: 'Start with notes. Add what fits.',
		featuresIntro:
			'Open a folder and write in a clean Markdown editor right away. Turn on tasks, boards, calendar, or AI whenever a workspace needs them.',
		exploreProduct: 'Explore product',
		solutionsLabel: 'Solutions',
		features: [
			{
				id: 'organize',
				label: 'Organize',
				title: 'Ready-made tools out of the box',
				body: 'Turn on Tasks, Projects, and Calendar when you need them. Every task links back to the note that created it.',
				part: 'calendar-day',
			},
			{
				id: 'own',
				label: 'Own',
				title: 'Plain Markdown files you keep',
				body: 'Every note, task, and project lives in a folder you choose. Edit or back it up with any tool you already use.',
				part: 'file-tree',
			},
			{
				id: 'find',
				label: 'Find',
				title: 'Search names and contents',
				body: 'Type a word to jump straight to matching file names, notes, and tasks across your entire workspace.',
				part: 'palette',
			},
			{
				id: 'extend',
				label: 'Extend',
				title: 'Every feature is a plugin',
				body: 'Tasks, Projects, Calendar, Voice, and AI run as plugins you can toggle or replace per folder, alongside external tools via MCP.',
				part: 'mcp',
			},
		],
		pluginsHeading: 'Everything is a plugin.',
		pluginsIntro:
			'Your folder and Markdown editor are the core. Tasks, Projects, Calendar, Voice, and AI are plugins you turn on per workspace, switch off whenever you want, or swap for your own.',
		pluginPillars: [
			{
				title: 'Built-in features are plugins',
				body: 'Tasks, Projects, Calendar, AI, and Voice use the exact same plugin system as third-party plugins.',
			},
			{
				title: 'You and your AI share the same tools',
				body: 'Turn on Tasks or Calendar for a folder, and both your sidebar and your AI gain those tools immediately.',
			},
			{
				title: 'Your folder is the database',
				body: 'Turning a plugin off hides its screen and leaves its Markdown files intact. Edit, back up, or move your folder with any tool.',
			},
		],
		aiHeading: 'The AI writes your tasks into your folder.',
		aiIntro:
			'Ask about your notes, tasks, and projects, or tell the AI to add a task and move a due date. In Auto, Noura asks before deleting a file, stepping outside the task’s scope, or acting on a new site.',
		aiCards: [
			{
				id: 'providers',
				title: 'Bring your own AI',
				body: 'Use keys for 300+ providers, run local models via Ollama, or sign in with ChatGPT Plus or Pro. Web search needs no key, answers cite their sources, and keys stay in your OS credential store.',
				href: '/product/ai/',
				linkLabel: 'Explore AI',
			},
			{
				id: 'orbs',
				title: 'Orbs run on a schedule',
				body: 'Describe an agent in a file, start it from Orbs Home with a question, or let it run on a schedule or after a meeting, limited to the workspace tools you list.',
				href: '/product/orbs/',
				linkLabel: 'Explore Orbs',
			},
			{
				id: 'mcp',
				title: 'Connect external tools via MCP',
				body: 'Point Claude Desktop or Cursor at your workspace through the Model Context Protocol. MCP runs without prompts, so connect tools you trust.',
				href: '/product/mcp/',
				linkLabel: 'Explore MCP',
			},
		],
		privacyHeading: 'Yours by default.',
		privacyIntro:
			'Noura runs on your computer and saves your work as ordinary files. The app needs no account, and anyone can read the code.',
		proofs: [
			{
				title: 'Ordinary files',
				body: 'Open your workspace in any text editor, today or ten years from now.',
				icon: FileTextIcon,
			},
			{
				title: 'Works offline',
				body: 'Read and edit everything without an internet connection.',
				icon: WifiOffIcon,
			},
			{
				title: 'No account needed',
				body: 'Install the app and start writing. Sync is the one part that needs an account.',
				icon: LaptopIcon,
			},
			{
				title: 'Open source',
				body: 'MIT licensed from the desktop app to the sync server. Read the code, change it, or run your own build.',
				icon: Code2Icon,
			},
			{
				title: 'Encrypted sync',
				body: 'Optional sync encrypts every file on your computer before upload, so our servers never read your workspace.',
				icon: LockIcon,
			},
			{
				title: 'No tracking in the app',
				body: 'The app sends us no analytics or crash reports. The website counts visits without cookies.',
				icon: EyeOffIcon,
			},
		],
		faqHeading: 'Questions, answered.',
		faqMore: 'Something else?',
		faqLink: 'Ask on GitHub',
		faqs: [
			{
				question: 'What is Noura?',
				answer:
					'Noura is a desktop app for notes, tasks, projects, and your calendar, with AI chat built in. It saves everything as Markdown files in a folder you choose.',
			},
			{
				question: 'Is Noura free?',
				answer:
					'Yes. The app is free, and the source code is open under the MIT license. Sync has a free plan and two paid ones.',
			},
			{
				question: 'Where does my data live?',
				answer:
					'In a folder on your computer. Every note, task, and project is an ordinary Markdown file you can back up, move, or open in any other editor.',
			},
			{
				question: 'How do updates work?',
				answer:
					'Noura checks for a new version in the background and downloads it for you. When it is ready, you choose when to restart. Noura saves your open drafts first, and every update is signed so your computer only installs releases from us. The Linux .deb package is the exception: it doesn’t update itself, so install new versions from this page.',
			},
			{
				question: 'Can I edit my files outside Noura?',
				answer:
					'Yes. Edit, move, or rename files with any app. Noura picks up the changes and asks you to review when two edits overlap.',
			},
			{
				question: 'Can AI read my workspace?',
				answer:
					'In a chat, the AI reads your notes, tasks, and projects and sends what it reads to the provider you chose. New chats start in Auto: edits inside the task’s scope run, and Noura asks before deleting, stepping outside that scope, or acting on a new site. Turn on Ask before the AI changes your workspace on the AI plugin’s page in Settings > Plugins to confirm every change. An Orb can call only the tools its file lists. AI tools you connect through MCP get no prompt when they read or edit your notes and tasks, so connect ones you trust.',
			},
			{
				question: 'Do I need an account?',
				answer:
					'Not for the app, which works offline. Sync needs a free account.',
			},
			{
				question: 'Can I sync my workspace between devices?',
				answer:
					'Yes. Turn on end-to-end encrypted sync to keep a workspace on all your devices and share it with others. The Free plan syncs one workspace with 100 MB. Standard adds storage and members, and Plus adds workspaces and larger files. You can also host the sync server yourself.',
				link: { href: '/pricing/', label: 'See sync plans' },
			},
			{
				question: 'Which platforms does Noura support?',
				answer:
					'Noura runs on macOS, Windows, and Linux. Download the installer for your computer from this page.',
			},
		],
		downloadHeading: 'Start with a folder. Keep it forever.',
		downloadIntro:
			'Noura is free and open source. Install it once, and it updates itself when a new version ships.',
		downloadSyncLead: 'Want your workspace on your other computers?',
		downloadSyncLink: 'Add end-to-end encrypted sync',
		alphaNote: 'Early alpha. Keep backups of important files.',
		yourComputer: 'Your computer',
		downloadBtn: 'Download',
		signedUpdates:
			'Signed updates download in the background, except with the .deb package.',
		allReleases: 'See all releases',
		buildFromSource: 'Build from source',
		copy: 'Copy',
		copied: 'Copied',
		copiedSr: 'Commands copied to clipboard',
		sourcePrereq: 'Requires rustup, plus NASM on Intel and AMD.',
		setupGuide: 'Read the setup guide',
	},
	fr: {
		title: 'Noura : espace libre et local pour notes, tâches et IA',
		description:
			'Notes, tâches, projets, calendrier, dictée vocale et IA dans une application libre sous licence MIT. Vos fichiers Markdown restent dans un dossier à vous.',
		ogImageAlt:
			'L’application Noura avec une note ouverte dans l’éditeur Markdown',
		heroHeading: ['L’espace de travail ouvert', 'pour les humains et l’IA.'],
		heroIntro:
			'Commencez à écrire dans un éditeur Markdown simple, puis activez Tâches, Projets, Calendrier, Voix et IA comme extensions par dossier. Tout reste en fichiers ordinaires sur votre ordinateur, sous licence MIT.',
		downloadFor: (p) => `Télécharger pour ${p}`,
		downloadGeneric: 'Télécharger Noura',
		starGithub: 'Suivre sur GitHub',
		firstOpenWarn: (p) =>
			`${p} peut afficher un avertissement à la première ouverture de Noura.`,
		whatToDo: 'Quoi faire',
		featuresHeading: 'Commencez par les notes. Ajoutez au besoin.',
		featuresIntro:
			'Ouvrez un dossier et écrivez immédiatement dans un éditeur Markdown épuré. Activez tâches, tableaux, calendrier ou IA dès qu’un espace en a besoin.',
		exploreProduct: 'Explorer le produit',
		solutionsLabel: 'Solutions',
		features: [
			{
				id: 'organize',
				label: 'Organiser',
				title: 'Des outils prêts à l’emploi',
				body: 'Activez Tâches, Projets et Calendrier au besoin. Chaque tâche renvoie directement vers la note qui l’a créée.',
				part: 'calendar-day',
			},
			{
				id: 'own',
				label: 'Posséder',
				title: 'Des fichiers Markdown qui vous appartiennent',
				body: 'Chaque note, tâche et projet vit dans le dossier de votre choix. Sauvegardez ou modifiez vos fichiers avec vos outils habituels.',
				part: 'file-tree',
			},
			{
				id: 'find',
				label: 'Retrouver',
				title: 'Cherchez noms et contenus',
				body: 'Tapez un mot pour accéder aussitôt aux noms de fichiers, notes et tâches correspondants dans tout votre espace.',
				part: 'palette',
			},
			{
				id: 'extend',
				label: 'Étendre',
				title: 'Chaque fonction est une extension',
				body: 'Tâches, Projets, Calendrier, Voix et IA fonctionnent comme des extensions activables ou remplaçables par dossier, avec accès MCP.',
				part: 'mcp',
			},
		],
		pluginsHeading: 'Tout est une extension.',
		pluginsIntro:
			'Votre dossier et l’éditeur Markdown forment le cœur. Tâches, Projets, Calendrier, Voix et IA sont des extensions que vous activez par espace, désactivez au besoin ou remplacez par les vôtres.',
		pluginPillars: [
			{
				title: 'Les outils intégrés sont des extensions',
				body: 'Tâches, Projets, Calendrier, IA et Voix utilisent exactement le même système d’extensions que les extensions tierces.',
			},
			{
				title: 'Vous et votre IA partagez les mêmes outils',
				body: 'Activez Tâches ou Calendrier pour un dossier, et votre barre latérale comme votre IA gagnent aussitôt ces outils.',
			},
			{
				title: 'Votre dossier est la base de données',
				body: 'Désactiver une extension masque sa vue tout en laissant ses fichiers Markdown intacts. Modifiez ou déplacez votre dossier avec n’importe quel outil.',
			},
		],
		aiHeading: 'L’IA écrit vos tâches dans votre dossier.',
		aiIntro:
			'Interrogez vos notes, tâches et projets, ou demandez à l’IA d’ajouter une tâche et de déplacer une échéance. En mode Auto, Noura demande avant de supprimer un fichier, de sortir du périmètre prévu ou d’agir sur un nouveau site.',
		aiCards: [
			{
				id: 'providers',
				title: 'Utilisez votre propre IA',
				body: 'Branchez vos clés pour plus de 300 fournisseurs, exécutez des modèles locaux via Ollama ou utilisez votre forfait ChatGPT Plus ou Pro. La recherche web ne demande aucune clé et les réponses citent leurs sources; vos clés restent dans le trousseau du système.',
				href: '/fr/product/ai/',
				linkLabel: 'Explorer l’IA',
			},
			{
				id: 'orbs',
				title: 'Des Orbs sur horaire',
				body: 'Décrivez un agent dans un fichier, lancez-le depuis l’accueil des Orbs avec une question, ou laissez-le tourner selon un horaire ou après une réunion, limité aux outils listés.',
				href: '/fr/product/orbs/',
				linkLabel: 'Explorer les Orbs',
			},
			{
				id: 'mcp',
				title: 'Branchez vos outils externes via MCP',
				body: 'Pointez Claude Desktop ou Cursor vers votre espace grâce au protocole MCP. MCP agit sans confirmation, donc ne connectez que des outils de confiance.',
				href: '/fr/product/mcp/',
				linkLabel: 'Explorer MCP',
			},
		],
		privacyHeading: 'À vous par défaut.',
		privacyIntro:
			'Noura tourne sur votre ordinateur et enregistre votre travail dans des fichiers ordinaires. L’application ne demande aucun compte et le code est ouvert.',
		proofs: [
			{
				title: 'Fichiers ordinaires',
				body: 'Ouvrez votre espace dans n’importe quel éditeur de texte, aujourd’hui ou dans dix ans.',
				icon: FileTextIcon,
			},
			{
				title: 'Fonctionne hors ligne',
				body: 'Lisez et modifiez tout votre travail sans connexion Internet.',
				icon: WifiOffIcon,
			},
			{
				title: 'Aucun compte requis',
				body: 'Installez l’application et commencez à écrire. Seule la synchronisation demande un compte.',
				icon: LaptopIcon,
			},
			{
				title: 'Code libre MIT',
				body: 'De l’application de bureau au serveur de synchronisation, tout est libre sous licence MIT.',
				icon: Code2Icon,
			},
			{
				title: 'Synchronisation chiffrée',
				body: 'La synchronisation facultative chiffre chaque fichier sur votre appareil avant l’envoi.',
				icon: LockIcon,
			},
			{
				title: 'Aucun pistage dans l’application',
				body: 'L’application n’envoie ni télémétrie, ni analytique, ni rapports de plantage. Le site compte les visites sans témoins.',
				icon: EyeOffIcon,
			},
		],
		faqHeading: 'Questions fréquentes.',
		faqMore: 'Une autre question?',
		faqLink: 'Demander sur GitHub',
		faqs: [
			{
				question: 'Qu’est-ce que Noura?',
				answer:
					'Noura est une application de bureau pour vos notes, tâches, projets et votre calendrier, avec clavardage IA intégré. Elle enregistre tout en fichiers Markdown dans le dossier de votre choix.',
			},
			{
				question: 'Est-ce que Noura est gratuit?',
				answer:
					'Oui. L’application est gratuite et son code est libre sous licence MIT. La synchronisation propose un forfait gratuit et deux forfaits payants.',
			},
			{
				question: 'Où vivent mes données?',
				answer:
					'Dans un dossier sur votre ordinateur. Chaque note, tâche et projet est un fichier Markdown ordinaire que vous pouvez sauvegarder, déplacer ou ouvrir ailleurs.',
			},
			{
				question: 'Comment fonctionnent les mises à jour?',
				answer:
					'Noura vérifie et télécharge les nouvelles versions signées en arrière-plan, puis vous choisissez quand redémarrer. Le paquet Linux .deb fait exception et se met à jour depuis cette page.',
			},
			{
				question: 'Puis-je modifier mes fichiers hors de Noura?',
				answer:
					'Oui. Modifiez, déplacez ou renommez vos fichiers avec n’importe quel outil. Noura détecte les changements et vous invite à réviser en cas de conflit.',
			},
			{
				question: 'L’IA peut-elle lire mon espace?',
				answer:
					'Dans le clavardage, l’IA lit vos notes, tâches et projets et envoie ce qu’elle lit au fournisseur que vous avez choisi. Les nouveaux clavardages démarrent en mode Auto : les modifications dans le périmètre de la tâche s’exécutent, et Noura demande avant de supprimer, de sortir de ce périmètre ou d’agir sur un nouveau site. Activez l’option Ask before the AI changes your workspace dans la page de l’extension IA (Paramètres > Extensions) pour confirmer chaque modification. Un Orb ne peut appeler que les outils listés dans son fichier. Les outils externes branchés via MCP agissent sans confirmation.',
			},
			{
				question: 'Ai-je besoin d’un compte?',
				answer:
					'Pas pour l’application locale, qui fonctionne hors ligne. Seule la synchronisation demande un compte gratuit.',
			},
			{
				question: 'Puis-je synchroniser mon espace entre appareils?',
				answer:
					'Oui. Activez la synchronisation chiffrée de bout en bout pour garder un espace à jour sur vos appareils et le partager. Le forfait Gratuit inclut 1 espace et 100 Mo; Standard et Plus ajoutent stockage, membres et espaces. Vous pouvez aussi auto-héberger le serveur.',
				link: { href: '/fr/pricing/', label: 'Voir les tarifs' },
			},
			{
				question: 'Quels systèmes sont pris en charge?',
				answer:
					'Noura fonctionne sur macOS, Windows et Linux. Téléchargez l’installateur pour votre ordinateur depuis cette page.',
			},
		],
		downloadHeading: 'Commencez avec un dossier. Gardez-le pour toujours.',
		downloadIntro:
			'Noura est gratuit et libre. Installez-le une fois et il se met à jour automatiquement à chaque nouvelle version.',
		downloadSyncLead: 'Besoin de votre espace sur vos autres ordinateurs?',
		downloadSyncLink: 'Ajouter la synchronisation chiffrée',
		alphaNote:
			'Version alpha. Conservez des sauvegardes de vos fichiers importants.',
		yourComputer: 'Votre ordinateur',
		downloadBtn: 'Télécharger',
		signedUpdates:
			'Les mises à jour signées se téléchargent en arrière-plan, sauf avec le paquet .deb.',
		allReleases: 'Voir toutes les versions',
		buildFromSource: 'Compiler depuis les sources',
		copy: 'Copier',
		copied: 'Copié',
		copiedSr: 'Commandes copiées dans le presse-papiers',
		sourcePrereq: 'Requiert rustup, ainsi que NASM sur Intel et AMD.',
		setupGuide: 'Lire le guide d’installation',
	},
};
