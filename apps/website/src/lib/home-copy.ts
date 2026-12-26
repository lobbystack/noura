import type { Component } from 'svelte';
import type { BentoVisualName } from '$lib/components/HomeBentoVisual.svelte';
import type { Locale } from '$lib/i18n';
import type { Platform } from '$lib/site-config';

import Code2Icon from '$lib/components/icons/code-2.svelte';
import CpuIcon from '$lib/components/icons/cpu.svelte';
import FileTextIcon from '$lib/components/icons/file-text.svelte';
import LockIcon from '$lib/components/icons/lock.svelte';
import ShieldCheckIcon from '$lib/components/icons/shield-check.svelte';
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
		visual: BentoVisualName;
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
	downloadMeta: Record<Platform, { detail: string; installNote?: string }>;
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
		title: 'Noura: The Open Workspace for Teams and AI Agents',
		description:
			'Give your team and your AI agents one shared brain stored as plain Markdown files you own forever. Tasks, projects, calendar, graph, voice, Chat, and long-running Orbs under the MIT license.',
		ogImageAlt:
			'Noura running a scheduled Orb inside an open Markdown team workspace',
		heroHeading: ['The open workspace', 'for teams and AI agents.'],
		heroIntro:
			'Give your team and your AI agents one shared brain. Notes, tasks, projects, calendar, voice, and long-running agents all live as plain Markdown files in a folder you own.',
		downloadFor: (p) => `Download for ${p}`,
		downloadGeneric: 'Download Noura',
		starGithub: 'Star on GitHub',
		firstOpenWarn: (p) => `${p} may warn you the first time you open Noura.`,
		whatToDo: 'What to do',
		featuresHeading: 'Delegate real work. Own every file.',
		featuresIntro:
			'Put your company context in one open Markdown folder so your team stays aligned and your AI agents can pick up tasks right away.',
		exploreProduct: 'Explore product',
		solutionsLabel: 'Solutions',
		features: [
			{
				id: 'orbs',
				label: 'Agents',
				title: 'Delegate to long-running agents',
				body: 'Hand recurring work to Orbs. They check your workspace on a schedule or when files change, create tasks, draft docs, and pause for your approval before changing anything risky.',
				visual: 'orbs',
			},
			{
				id: 'markdown',
				label: 'Open format',
				title: 'Everything is Markdown, so AI acts across all of it',
				body: 'Every note, task, project, calendar event, and transcript lives as plain Markdown. Your agents read and update your whole folder directly, and you can move every file anytime.',
				visual: 'markdown',
			},
			{
				id: 'teams',
				label: 'Private by default',
				title: 'Built for teams, private by default',
				body: 'Share an end-to-end encrypted workspace with up to 20 people under one owner plan, or self-host the MIT sync server on your own machine.',
				visual: 'teams',
			},
			{
				id: 'plugins',
				label: 'Modular',
				title: 'Everything is a plugin',
				body: 'Turn on Tasks, Projects, Calendar, Graph, Voice, Chat, and Orbs per folder, or ask Chat to build any custom plugin you need, from a Pomodoro timer to a tracker for your team.',
				visual: 'plugins',
			},
		],
		pluginsHeading: 'Everything is a plugin.',
		pluginsIntro:
			'Your open folder and Markdown editor are the core. Tasks, Projects, Calendar, Graph, Voice, Chat, and Orbs are ready to add today on the exact same plugin boundary designed to expand toward future team chat, calls, and custom company tools.',
		pluginPillars: [
			{
				title: 'Start clean, grow into a company OS',
				body: 'Open any folder and start writing notes on day one. Turn on Tasks, Projects, Calendar, Graph, Voice, Chat, and Orbs per folder, with room for future team communication plugins in the same open workspace.',
			},
			{
				title: 'Ask AI to build new plugins',
				body: 'Describe any tool or app you want in Chat. Noura writes, compiles offline, and adds a sandboxed plugin you can undo, so both your sidebar and your agents gain its tools.',
			},
			{
				title: 'Portable files forever',
				body: 'Every plugin saves ordinary Markdown inside your folder. Turn a plugin off or open your files in another editor later, and everything stays intact on disk.',
			},
		],
		aiHeading: 'Everything is Markdown. AI is great at Markdown.',
		aiIntro:
			'Because your entire workspace is plain files, Chat and Orbs can pick up open tasks, check your schedule, run commands inside an OS sandbox, and connect to your other tools over MCP. You approve every sensitive step on your device.',
		aiCards: [
			{
				id: 'orbs',
				title: 'Long-running Orbs',
				body: 'Define proactive agents in plain Markdown to run on a schedule, watch files, or follow up after meetings. Orbs keep persistent Markdown memory, run commands in an OS sandbox, and pause for your device-signed approval before risky steps.',
				href: '/product/orbs/',
				linkLabel: 'Explore Orbs',
			},
			{
				id: 'providers',
				title: 'Your models, zero credit tax',
				body: 'Connect keys for 300+ providers, sign in with ChatGPT Plus or Pro, or run local models offline through Ollama. Keys stay in your OS keychain, web search cites its sources with no extra key, and Noura adds zero markup on tokens.',
				href: '/product/ai/',
				linkLabel: 'Explore AI Chat',
			},
			{
				id: 'mcp',
				title: 'Connect any tool via MCP',
				body: 'Give Chat and Orbs on-demand access to external work tools without flooding context, or point external coding agents at your Noura folder through the built-in MCP server. External MCP clients run without prompts, so connect tools you trust.',
				href: '/product/mcp/',
				linkLabel: 'Explore MCP',
			},
		],
		privacyHeading: 'A shared brain you never lose.',
		privacyIntro:
			'Closed cloud tools keep company knowledge inside proprietary databases and charge per-seat fees plus AI credit taxes. Noura stores every file as plain Markdown on your devices, encrypts sync end to end, and publishes every line of code under MIT.',
		proofs: [
			{
				title: 'Portable Markdown files',
				body: 'Open, back up, or move every note, task, project, and agent memory file with any tool, today or ten years from now.',
				icon: FileTextIcon,
			},
			{
				title: 'Device-signed agent grants',
				body: 'Orbs run commands inside an OS sandbox and pause for your approval before deleting files, reaching unseen hosts, or widening access.',
				icon: ShieldCheckIcon,
			},
			{
				title: 'End-to-end encrypted sync',
				body: 'Optional hosted sync encrypts every file on your device before upload for up to 20 members, or self-host the MIT sync server yourself.',
				icon: LockIcon,
			},
			{
				title: 'Works completely offline',
				body: 'Read, write, transcribe meetings, and run local Ollama models with zero internet connection and no account required.',
				icon: WifiOffIcon,
			},
			{
				title: 'MIT open source',
				body: 'Every part from the desktop app to the sync server is MIT licensed. Inspect the code, modify it, or run your own build.',
				icon: Code2Icon,
			},
			{
				title: 'No metered AI credits',
				body: 'Bring your own API keys, a ChatGPT plan, or local Ollama models. The app collects zero telemetry, and the website uses zero cookies.',
				icon: CpuIcon,
			},
		],
		faqHeading: 'Questions, answered.',
		faqMore: 'Something else?',
		faqLink: 'Ask on GitHub',
		faqs: [
			{
				question: 'What is Noura?',
				answer:
					'Noura is an MIT open-source, local-first workspace where your team and your AI agents work from the same plain Markdown folder. Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs are ready to add as optional plugins, and the same plugin boundary is built to expand toward future team communication plugins and custom internal tools.',
			},
			{
				question: 'How are Orbs different from regular AI chat?',
				answer:
					'Chat is interactive when you want to work through notes, tasks, shell commands, or build a custom plugin together. Orbs are long-running autonomous agents defined as Markdown files: they run on schedules or after workspace events like finished calls, keep persistent Markdown memory, execute inside an OS sandbox, and pause behind device-signed approval gates.',
			},
			{
				question: 'Can my team share one workspace without paying per seat?',
				answer:
					'Yes. Optional end-to-end encrypted sync is priced per workspace owner rather than per seat. Free syncs one workspace (100 MB) for up to 4 members, Standard ($4/mo billed yearly) covers up to 20 members (1 GB), and Plus ($8/mo billed yearly) covers 10 workspaces and 10 GB. You can also self-host the MIT sync server free.',
				link: { href: '/pricing/', label: 'See sync plans' },
			},
			{
				question: 'How does Noura keep AI agents safe on my computer?',
				answer:
					'Chat and Orbs start in Auto mode, where reads and reversible edits inside scope run while Noura pauses before deleting a file, stepping outside scope, or contacting a new host. Shell commands run inside an OS sandbox, Orb capability grants are signed by your device, every finished run includes Undo run, and you can switch to Ask first to confirm every change. External clients connected to the inbound MCP server run without prompts, so connect tools you trust.',
			},
			{
				question: 'Does Noura charge AI credits or lock me into one model?',
				answer:
					'No. Connect API keys for 300+ providers, sign in with ChatGPT Plus or Pro, or run local Ollama models completely offline. Keys stay inside your OS keychain, and Noura charges zero markup on tokens. Only what an agent reads is sent to the cloud provider you select; Ollama keeps everything on your computer.',
			},
			{
				question: 'What happens to my files if I stop using Noura?',
				answer:
					'Every note, task, project, transcript, and agent memory record stays on disk as ordinary Markdown files. Open, edit, or move your entire folder with any other editor or Git setup at any time.',
			},
			{
				question: 'Can AI build custom plugins for anything I need?',
				answer:
					'Yes. Describe what your team needs in Chat, and Noura writes, compiles offline, and adds a sandboxed plugin you can undo. Developers can also build sandboxed plugins directly in Rust or TypeScript.',
			},
			{
				question: 'Which platforms does Noura support, and how do updates work?',
				answer:
					'Noura runs natively on macOS, Windows, and Linux with no account required for local use. Signed updates download in the background and install when you restart. The Linux .deb and .rpm packages update with your system. If you have a .deb from before 0.8.0, install the new one from this page once.',
			},
		],
		downloadHeading: 'Move your work into an open workspace.',
		downloadIntro:
			'Noura is free and MIT open source. Open any folder on macOS, Windows, or Linux with no account required.',
		downloadSyncLead: 'Sharing across devices or with a team of up to 20?',
		downloadSyncLink: 'See end-to-end encrypted sync plans',
		downloadMeta: {
			macOS: { detail: 'Apple silicon and Intel' },
			Windows: {
				detail: 'Windows 10 and 11',
				installNote:
					'If Windows SmartScreen warns you, choose More info, then Run anyway.',
			},
			Linux: { detail: 'AppImage for x86_64' },
		},
		alphaNote: 'Early alpha. Keep backups of important files.',
		yourComputer: 'Your computer',
		downloadBtn: 'Download',
		signedUpdates:
			'Signed updates download in the background, except with the .deb and .rpm packages.',
		allReleases: 'See all releases',
		buildFromSource: 'Build from source',
		copy: 'Copy',
		copied: 'Copied',
		copiedSr: 'Commands copied to clipboard',
		sourcePrereq: 'Requires rustup, plus NASM on Intel and AMD.',
		setupGuide: 'Read the setup guide',
	},
	fr: {
		title: 'Noura : l’espace de travail ouvert pour les équipes et les agents IA',
		description:
			'Offrez à votre équipe et à vos agents IA un cerveau partagé en fichiers Markdown ordinaires qui vous appartiennent pour toujours. Tâches, projets, calendrier, graphe, voix, Chat et Orbs autonomes sous licence MIT.',
		ogImageAlt:
			'Noura exécutant un Orb planifié dans un espace d’équipe Markdown ouvert',
		heroHeading: [
			'L’espace de travail ouvert',
			'pour les équipes et les agents IA.',
		],
		heroIntro:
			'Offrez à votre équipe et à vos agents IA un seul cerveau partagé. Notes, tâches, projets, calendrier, voix et agents autonomes vivent tous en fichiers Markdown ordinaires dans un dossier à vous.',
		downloadFor: (p) => `Télécharger pour ${p}`,
		downloadGeneric: 'Télécharger Noura',
		starGithub: 'Suivre sur GitHub',
		firstOpenWarn: (p) =>
			`${p} peut afficher un avertissement à la première ouverture de Noura.`,
		whatToDo: 'Quoi faire',
		featuresHeading: 'Déléguez le vrai travail. Gardez chaque fichier.',
		featuresIntro:
			'Réunissez le contexte de votre entreprise dans un seul dossier Markdown ouvert pour que votre équipe reste alignée et que vos agents IA prennent le relais aussitôt.',
		exploreProduct: 'Explorer le produit',
		solutionsLabel: 'Solutions',
		features: [
			{
				id: 'orbs',
				label: 'Agents',
				title: 'Déléguez à des agents autonomes',
				body: 'Confiez le travail répétitif aux Orbs. Ils vérifient votre espace selon un horaire ou dès qu’un fichier change, créent des tâches, rédigent des documents et attendent votre feu vert avant tout geste risqué.',
				visual: 'orbs',
			},
			{
				id: 'markdown',
				label: 'Format ouvert',
				title: 'Tout est en Markdown, donc l’IA agit partout',
				body: 'Chaque note, tâche, projet, événement et transcription reste en Markdown ordinaire. Vos agents lisent et mettent à jour tout votre dossier directement, et vous pouvez déplacer vos fichiers quand vous voulez.',
				visual: 'markdown',
			},
			{
				id: 'teams',
				label: 'Privé par défaut',
				title: 'Pensé pour les équipes, privé par défaut',
				body: 'Partagez un espace chiffré de bout en bout jusqu’à 20 personnes sous un seul forfait propriétaire, ou auto-hébergez le serveur MIT sur votre propre machine.',
				visual: 'teams',
			},
			{
				id: 'plugins',
				label: 'Modulaire',
				title: 'Tout est une extension',
				body: 'Activez Tâches, Projets, Calendrier, Graphe, Voix, Chat et Orbs par dossier, ou demandez au Chat de bâtir n’importe quelle extension sur mesure, d’un minuteur Pomodoro à un outil interne pour votre équipe.',
				visual: 'plugins',
			},
		],
		pluginsHeading: 'Tout est une extension.',
		pluginsIntro:
			'Votre dossier ouvert et l’éditeur Markdown forment le cœur. Tâches, Projets, Calendrier, Graphe, Voix, Chat et Orbs s’ajoutent dès aujourd’hui sur la même base d’extensions conçue pour accueillir à terme le clavardage d’équipe, les appels et vos outils internes.',
		pluginPillars: [
			{
				title: 'Partez léger, bâtissez l’espace complet de votre équipe',
				body: 'Ouvrez un dossier et écrivez dès le premier jour. Activez Tâches, Projets, Calendrier, Graphe, Voix, Chat et Orbs au besoin, avec de la place pour de futures extensions de communication d’équipe dans le même dossier.',
			},
			{
				title: 'Demandez à l’IA de créer de nouvelles extensions',
				body: 'Décrivez dans le Chat l’outil qu’il manque à votre équipe. Noura écrit, compile hors ligne et ajoute une extension isolée que vous pouvez retirer, pour que votre barre latérale et vos agents disposent aussitôt de ses outils.',
			},
			{
				title: 'Des fichiers portables pour toujours',
				body: 'Chaque extension enregistre du Markdown ordinaire dans votre dossier. Désactivez une extension ou changez d’éditeur plus tard : vos fichiers restent intacts sur le disque.',
			},
		],
		aiHeading: 'Tout est en Markdown. L’IA maîtrise le Markdown.',
		aiIntro:
			'Comme tout votre espace vit en fichiers ordinaires, le Chat et les Orbs reprennent les tâches ouvertes, consultent votre horaire, lancent des commandes dans un bac à sable système et se branchent à vos autres outils via MCP. Vous approuvez chaque étape sensible sur votre appareil.',
		aiCards: [
			{
				id: 'orbs',
				title: 'Des Orbs autonomes dans la durée',
				body: 'Définissez des agents proactifs en Markdown pour tourner selon un horaire, surveiller vos fichiers ou faire le suivi après une réunion. Chaque Orb conserve sa mémoire en Markdown, exécute ses commandes en bac à sable et attend votre approbation signée avant tout geste risqué.',
				href: '/fr/product/orbs/',
				linkLabel: 'Explorer les Orbs',
			},
			{
				id: 'providers',
				title: 'Vos modèles, zéro taxe en crédits',
				body: 'Branchez vos clés pour plus de 300 fournisseurs, connectez votre forfait ChatGPT Plus ou Pro, ou lancez des modèles locaux hors ligne avec Ollama. Vos clés restent dans le trousseau du système, la recherche web cite ses sources sans clé en plus et Noura n’ajoute aucune marge sur les jetons.',
				href: '/fr/product/ai/',
				linkLabel: 'Explorer le Chat IA',
			},
			{
				id: 'mcp',
				title: 'Branchez n’importe quel outil via MCP',
				body: 'Donnez au Chat et aux Orbs un accès à la demande à vos outils externes sans saturer le contexte, ou reliez vos agents de code externes à votre dossier Noura grâce au serveur MCP intégré. Les clients MCP externes agissent sans confirmation, donc ne connectez que des outils de confiance.',
				href: '/fr/product/mcp/',
				linkLabel: 'Explorer MCP',
			},
		],
		privacyHeading: 'Un cerveau partagé que vous ne perdez jamais.',
		privacyIntro:
			'Les nuages fermés retiennent le savoir de votre entreprise dans des bases propriétaires avec des frais par siège et des crédits IA au compteur. Noura garde chaque fichier en Markdown ordinaire sur vos appareils, chiffre la synchronisation de bout en bout et publie tout son code sous licence MIT.',
		proofs: [
			{
				title: 'Fichiers Markdown portables',
				body: 'Ouvrez, sauvegardez ou déplacez chaque note, tâche, projet et mémoire d’agent avec n’importe quel outil, aujourd’hui ou dans dix ans.',
				icon: FileTextIcon,
			},
			{
				title: 'Autorisations signées par l’appareil',
				body: 'Les Orbs exécutent leurs commandes en bac à sable système et attendent votre accord avant de supprimer un fichier, joindre un nouvel hôte ou élargir leurs droits.',
				icon: ShieldCheckIcon,
			},
			{
				title: 'Synchronisation chiffrée de bout en bout',
				body: 'La synchronisation hébergée chiffre chaque fichier avant l’envoi jusqu’à 20 membres, ou auto-hébergez vous-même le serveur MIT.',
				icon: LockIcon,
			},
			{
				title: 'Fonctionne entièrement hors ligne',
				body: 'Lisez, écrivez, transcrivez vos réunions et lancez des modèles Ollama en local sans connexion Internet ni compte.',
				icon: WifiOffIcon,
			},
			{
				title: 'Code libre MIT',
				body: 'De l’application de bureau au serveur de synchronisation, tout est sous licence MIT. Lisez le code, adaptez-le ou compilez votre propre version.',
				icon: Code2Icon,
			},
			{
				title: 'Aucun crédit IA au compteur',
				body: 'Apportez vos propres clés API, un forfait ChatGPT ou Ollama en local. L’application n’envoie aucune télémétrie et le site n’utilise aucun témoin.',
				icon: CpuIcon,
			},
		],
		faqHeading: 'Questions fréquentes.',
		faqMore: 'Une autre question?',
		faqLink: 'Demander sur GitHub',
		faqs: [
			{
				question: 'Qu’est-ce que Noura?',
				answer:
					'Noura est un espace de travail local et libre sous licence MIT où votre équipe et vos agents IA travaillent dans le même dossier Markdown ordinaire. Tâches, Projets, Calendrier, Graphe, Dictée, Transcription, Chat et Orbs s’ajoutent comme extensions facultatives, sur une architecture pensée pour accueillir à terme des extensions de communication d’équipe et vos propres outils internes.',
			},
			{
				question: 'Quelle est la différence entre les Orbs et un simple clavardage IA?',
				answer:
					'Le Chat est interactif lorsque vous travaillez sur vos fichiers, vos tâches ou une nouvelle extension en direct. Les Orbs sont des agents autonomes définis en Markdown : ils tournent selon un horaire ou après un événement comme une fin de réunion, tiennent une mémoire persistante en Markdown, tournent dans un bac à sable système et attendent une approbation signée par votre appareil.',
			},
			{
				question: 'Mon équipe peut-elle partager un espace sans payer par siège?',
				answer:
					'Oui. La synchronisation chiffrée facultative est facturée par propriétaire d’espace et non par utilisateur. Le forfait Gratuit synchronise 1 espace (100 Mo) jusqu’à 4 membres, Standard (4 $ US/mois en facturation annuelle) couvre jusqu’à 20 membres (1 Go) et Plus (8 $ US/mois annuel) ajoute 10 espaces et 10 Go. Vous pouvez aussi auto-héberger le serveur MIT gratuitement.',
				link: { href: '/fr/pricing/', label: 'Voir les tarifs' },
			},
			{
				question: 'Comment Noura encadre-t-il les agents IA sur mon ordinateur?',
				answer:
					'Le Chat et les Orbs démarrent en mode Auto : les lectures et modifications réversibles dans le périmètre s’exécutent, mais Noura pause avant de supprimer un fichier, de sortir du cadre ou de joindre un nouvel hôte. Les commandes tournent en bac à sable système, les permissions d’un Orb sont signées par votre appareil, chaque exécution offre un bouton Défaire les modifications, et le mode Demander d’abord confirme chaque changement. Les clients externes reliés au serveur MCP agissent sans confirmation, donc ne connectez que des outils de confiance.',
			},
			{
				question: 'Est-ce que Noura vend des crédits IA ou impose un modèle?',
				answer:
					'Non. Branchez vos clés API pour plus de 300 fournisseurs, utilisez votre forfait ChatGPT Plus ou Pro, ou faites tourner Ollama hors ligne. Vos clés restent dans le trousseau du système et Noura n’ajoute aucune majoration sur les jetons. Seul ce qu’un agent lit est envoyé au fournisseur infonuagique choisi, tandis qu’Ollama garde tout sur votre ordinateur.',
			},
			{
				question: 'Qu’arrive-t-il à mes fichiers si j’arrête d’utiliser Noura?',
				answer:
					'Chaque note, tâche, projet, transcription et mémoire d’agent reste sur votre disque sous forme de fichiers Markdown ordinaires. Vous pouvez ouvrir, modifier ou déplacer votre dossier entier avec n’importe quel autre éditeur ou dépôt Git.',
			},
			{
				question: 'L’IA peut-elle bâtir des extensions sur mesure pour mes besoins?',
				answer:
					'Oui. Décrivez votre besoin dans le Chat et Noura écrit, compile hors ligne et ajoute une extension isolée que vous pouvez retirer. Les développeurs peuvent aussi créer des extensions isolées en Rust ou en TypeScript.',
			},
			{
				question: 'Quels systèmes sont pris en charge et comment fonctionnent les mises à jour?',
				answer:
					'Noura tourne nativement sur macOS, Windows et Linux sans compte obligatoire en local. Les mises à jour signées se téléchargent en arrière-plan et s’appliquent au redémarrage. Les paquets Linux .deb et .rpm se mettent à jour avec votre système. Si vous avez un .deb antérieur à la version 0.8.0, installez une fois le nouveau depuis cette page.',
			},
		],
		downloadHeading: 'Passez votre travail dans un espace ouvert.',
		downloadIntro:
			'Noura est gratuit et libre sous licence MIT. Ouvrez n’importe quel dossier sur macOS, Windows ou Linux sans créer de compte.',
		downloadSyncLead:
			'Besoin de synchroniser vos appareils ou une équipe jusqu’à 20 personnes?',
		downloadSyncLink: 'Voir les forfaits de synchronisation chiffrée',
		downloadMeta: {
			macOS: { detail: 'Puce Apple et Intel' },
			Windows: {
				detail: 'Windows 10 et 11',
				installNote:
					'Si Windows SmartScreen affiche un avertissement, choisissez Informations complémentaires, puis Exécuter quand même.',
			},
			Linux: { detail: 'AppImage pour x86_64' },
		},
		alphaNote:
			'Version alpha. Conservez des sauvegardes de vos fichiers importants.',
		yourComputer: 'Votre ordinateur',
		downloadBtn: 'Télécharger',
		signedUpdates:
			'Les mises à jour signées se téléchargent en arrière-plan, sauf avec les paquets .deb et .rpm.',
		allReleases: 'Voir toutes les versions',
		buildFromSource: 'Compiler depuis les sources',
		copy: 'Copier',
		copied: 'Copié',
		copiedSr: 'Commandes copiées dans le presse-papiers',
		sourcePrereq: 'Requiert rustup, ainsi que NASM sur Intel et AMD.',
		setupGuide: 'Lire le guide d’installation',
	},
	es: {
		title: 'Noura: el espacio de trabajo abierto para equipos y agentes de IA',
		description:
			'Dale a tu equipo y a tus agentes de IA un cerebro compartido en archivos Markdown planos que conservas para siempre. Tareas, proyectos, calendario, grafo, voz, Chat y Orbs autónomos bajo licencia MIT.',
		ogImageAlt:
			'Noura ejecutando un Orb programado dentro de un espacio de equipo en Markdown abierto',
		heroHeading: [
			'El espacio de trabajo abierto',
			'para equipos y agentes de IA.',
		],
		heroIntro:
			'Dale a tu equipo y a tus agentes de IA un solo cerebro compartido. Notas, tareas, proyectos, calendario, voz y agentes autónomos viven como archivos Markdown planos en una carpeta tuya.',
		downloadFor: (p) => `Descargar para ${p}`,
		downloadGeneric: 'Descargar Noura',
		starGithub: 'Ver en GitHub',
		firstOpenWarn: (p) =>
			`${p} puede mostrar un aviso la primera vez que abras Noura.`,
		whatToDo: 'Qué hacer',
		featuresHeading: 'Delega trabajo real. Conserva cada archivo.',
		featuresIntro:
			'Reúne el contexto de tu empresa en una sola carpeta Markdown abierta para que tu equipo trabaje alineado y tus agentes de IA puedan tomar tareas de inmediato.',
		exploreProduct: 'Explorar el producto',
		solutionsLabel: 'Soluciones',
		features: [
			{
				id: 'orbs',
				label: 'Agentes',
				title: 'Delega en agentes autónomos',
				body: 'Entrega el trabajo repetitivo a los Orbs. Revisan tu espacio según un horario o al cambiar archivos, crean tareas, redactan documentos y se detienen a pedir tu aprobación antes de cualquier cambio riesgoso.',
				visual: 'orbs',
			},
			{
				id: 'markdown',
				label: 'Formato abierto',
				title: 'Todo es Markdown, así que la IA actúa en todo',
				body: 'Cada nota, tarea, proyecto, evento del calendario y transcripción vive en Markdown plano. Tus agentes leen y actualizan toda la carpeta directamente, y puedes mover tus archivos cuando quieras.',
				visual: 'markdown',
			},
			{
				id: 'teams',
				label: 'Privado por defecto',
				title: 'Hecho para equipos, privado por defecto',
				body: 'Comparte un espacio cifrado de extremo a extremo con hasta 20 personas bajo un solo plan titular, o aloja el servidor MIT en tu propia máquina.',
				visual: 'teams',
			},
			{
				id: 'plugins',
				label: 'Modular',
				title: 'Todo es un complemento',
				body: 'Activa Tareas, Proyectos, Calendario, Grafo, Voz, Chat y Orbs por carpeta, o pídele al Chat que construya cualquier complemento a medida, desde un temporizador Pomodoro hasta una herramienta interna para tu equipo.',
				visual: 'plugins',
			},
		],
		pluginsHeading: 'Todo es un plugin.',
		pluginsIntro:
			'Tu carpeta abierta y el editor Markdown son el núcleo. Tareas, Proyectos, Calendario, Grafo, Voz, Chat y Orbs ya están listos sobre la misma base de plugins preparada para crecer hacia chat de equipo, llamadas y herramientas internas en el futuro.',
		pluginPillars: [
			{
				title: 'Empieza ligero, crece hasta el espacio de toda tu empresa',
				body: 'Abre cualquier carpeta y escribe notas desde el primer día. Activa Tareas, Proyectos, Calendario, Grafo, Voz, Chat y Orbs cuando los necesites, con espacio para futuros plugins de comunicación en equipo en la misma carpeta.',
			},
			{
				title: 'Pídele a la IA que construya plugins nuevos',
				body: 'Describe en el Chat cualquier herramienta o app que necesites. Noura escribe, compila sin conexión y añade un plugin aislado que puedes quitar, dando sus herramientas tanto a tu barra lateral como a tus agentes.',
			},
			{
				title: 'Archivos portables para siempre',
				body: 'Cada plugin guarda Markdown normal dentro de tu carpeta. Si desactivas un plugin o cambias de editor más adelante, todos tus archivos siguen intactos en tu disco.',
			},
		],
		aiHeading: 'Todo es Markdown. La IA domina el Markdown.',
		aiIntro:
			'Como todo tu espacio vive en archivos planos, el Chat y los Orbs pueden tomar tareas abiertas, revisar tu agenda, ejecutar comandos dentro de un entorno aislado del sistema y conectarse a tus otras herramientas por MCP. Tú apruebas cada paso delicado en tu dispositivo.',
		aiCards: [
			{
				id: 'orbs',
				title: 'Orbs autónomos de larga duración',
				body: 'Define agentes proactivos en Markdown para correr según un horario, vigilar archivos o dar seguimiento tras una reunión. Cada Orb guarda memoria persistente en Markdown, corre comandos en un entorno aislado y espera tu aprobación firmada antes de cada paso riesgoso.',
				href: '/es/product/orbs/',
				linkLabel: 'Explorar Orbs',
			},
			{
				id: 'providers',
				title: 'Tus modelos, sin recargo por créditos',
				body: 'Conecta claves de más de 300 proveedores, inicia sesión con ChatGPT Plus o Pro, o usa modelos locales sin conexión con Ollama. Las claves se quedan en el llavero del sistema, la búsqueda web cita sus fuentes sin clave extra y Noura cobra cero margen sobre los tokens.',
				href: '/es/product/ai/',
				linkLabel: 'Explorar Chat de IA',
			},
			{
				id: 'mcp',
				title: 'Conecta cualquier herramienta por MCP',
				body: 'Dale al Chat y a los Orbs acceso bajo demanda a herramientas externas sin saturar el contexto, o apunta agentes de programación externos a tu carpeta de Noura mediante el servidor MCP integrado. Los clientes MCP externos actúan sin confirmaciones, así que conecta solo herramientas de confianza.',
				href: '/es/product/mcp/',
				linkLabel: 'Explorar MCP',
			},
		],
		privacyHeading: 'Un cerebro compartido que nunca pierdes.',
		privacyIntro:
			'Las herramientas cerradas en la nube retienen el conocimiento de tu empresa en bases propietarias con cuotas por usuario y créditos de IA medidos. Noura guarda cada archivo en Markdown plano en tus dispositivos, cifra la sincronización de extremo a extremo y publica todo su código bajo licencia MIT.',
		proofs: [
			{
				title: 'Archivos Markdown portables',
				body: 'Abre, respalda o mueve cada nota, tarea, proyecto y archivo de memoria de tus agentes con cualquier herramienta, hoy o dentro de diez años.',
				icon: FileTextIcon,
			},
			{
				title: 'Permisos firmados en tu dispositivo',
				body: 'Los Orbs ejecutan comandos en un entorno aislado del sistema y piden tu aprobación antes de borrar archivos, contactar un sitio nuevo o ampliar permisos.',
				icon: ShieldCheckIcon,
			},
			{
				title: 'Sincronización cifrada de extremo a extremo',
				body: 'La sincronización alojada cifra cada archivo en tu dispositivo antes de subirlo para hasta 20 miembros, o aloja gratis el servidor MIT por tu cuenta.',
				icon: LockIcon,
			},
			{
				title: 'Funciona totalmente sin conexión',
				body: 'Lee, escribe, transcribe reuniones y corre modelos locales de Ollama sin conexión a internet y sin crear una cuenta.',
				icon: WifiOffIcon,
			},
			{
				title: 'Código abierto MIT',
				body: 'Cada pieza, desde la aplicación de escritorio hasta el servidor de sincronización, tiene licencia MIT. Revisa el código, adáptalo o compila tu propia copia.',
				icon: Code2Icon,
			},
			{
				title: 'Sin créditos de IA medidos',
				body: 'Usa tus propias claves API, un plan de ChatGPT o Ollama en local. La app recoge cero telemetría y el sitio web usa cero cookies.',
				icon: CpuIcon,
			},
		],
		faqHeading: 'Preguntas frecuentes.',
		faqMore: '¿Tienes otra duda?',
		faqLink: 'Pregunta en GitHub',
		faqs: [
			{
				question: '¿Qué es Noura?',
				answer:
					'Noura es un espacio de trabajo local y de código abierto (MIT) donde tu equipo y tus agentes de IA trabajan sobre la misma carpeta Markdown. Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs se pueden añadir como plugins opcionales sobre una arquitectura preparada para sumar futuros plugins de comunicación en equipo y herramientas internas.',
			},
			{
				question: '¿En qué se diferencian los Orbs de un chat de IA normal?',
				answer:
					'El Chat es interactivo cuando trabajas en vivo sobre archivos, tareas o creas un plugin nuevo. Los Orbs son agentes autónomos definidos en archivos Markdown: corren según un horario o tras eventos como el fin de una reunión, mantienen memoria persistente en Markdown, se ejecutan en un entorno aislado del sistema y se detienen ante aprobaciones firmadas por tu dispositivo.',
			},
			{
				question: '¿Puede mi equipo compartir un espacio sin pagar por usuario?',
				answer:
					'Sí. La sincronización cifrada opcional se cobra por titular del espacio y no por asiento. El plan Gratis sincroniza 1 espacio (100 MB) para hasta 4 miembros, Estándar (4 US$/mes con pago anual) cubre hasta 20 miembros (1 GB) y Plus (8 US$/mes anual) suma 10 espacios y 10 GB. También puedes alojar el servidor MIT por tu cuenta sin coste.',
				link: { href: '/es/pricing/', label: 'Ver planes de sincronización' },
			},
			{
				question: '¿Cómo mantiene Noura seguros a los agentes de IA en mi equipo?',
				answer:
					'El Chat y los Orbs arrancan en modo Auto: ejecutan lecturas y cambios reversibles dentro del alcance y piden permiso antes de borrar archivos, salir del alcance o conectarse a un sitio nuevo. Los comandos corren en un entorno aislado del sistema, los permisos de cada Orb van firmados por tu dispositivo, cada ejecución se puede revertir con Deshacer ejecución y puedes pasar al modo Preguntar primero para confirmar cada cambio. Los clientes externos conectados al servidor MCP actúan sin confirmaciones, así que conecta solo herramientas de confianza.',
			},
			{
				question: '¿Noura cobra créditos de IA o me ata a un solo modelo?',
				answer:
					'No. Conecta claves API de más de 300 proveedores, inicia sesión con ChatGPT Plus o Pro o corre modelos locales con Ollama sin conexión. Tus claves se quedan en el llavero del sistema y Noura añade cero recargo sobre los tokens. Solo se envía al proveedor en la nube elegido lo que lee el agente, mientras que Ollama mantiene todo en tu equipo.',
			},
			{
				question: '¿Qué pasa con mis archivos si dejo de usar Noura?',
				answer:
					'Cada nota, tarea, proyecto, transcripción y archivo de memoria de tus agentes permanece en tu disco como Markdown plano. Puedes abrir, editar o mover toda tu carpeta con cualquier otro editor o repositorio Git cuando quieras.',
			},
			{
				question: '¿Puede la IA crear plugins a medida para lo que necesite?',
				answer:
					'Sí. Describe en el Chat lo que necesita tu equipo y Noura escribe, compila sin conexión y añade un plugin aislado que puedes quitar. Quienes programan también pueden crear plugins aislados en Rust o TypeScript.',
			},
			{
				question: '¿Qué sistemas operativos son compatibles y cómo se actualiza?',
				answer:
					'Noura corre de forma nativa en macOS, Windows y Linux sin requerir cuenta para uso local. Las actualizaciones firmadas se descargan en segundo plano y se aplican cuando reinicias. Los paquetes .deb y .rpm de Linux se actualizan con tu sistema. Si tienes un .deb anterior a la versión 0.8.0, instala una vez el nuevo desde esta página.',
			},
		],
		downloadHeading: 'Lleva tu trabajo a un espacio abierto.',
		downloadIntro:
			'Noura es gratuito y de código abierto bajo licencia MIT. Abre cualquier carpeta en macOS, Windows o Linux sin crear una cuenta.',
		downloadSyncLead:
			'¿Sincronizas varios equipos o trabajas con hasta 20 personas?',
		downloadSyncLink: 'Ver planes de sincronización cifrada',
		downloadMeta: {
			macOS: { detail: 'Apple Silicon e Intel' },
			Windows: {
				detail: 'Windows 10 y 11',
				installNote:
					'Si Windows SmartScreen muestra un aviso, elige Más información y luego Ejecutar de todas formas.',
			},
			Linux: { detail: 'AppImage para x86_64' },
		},
		alphaNote:
			'Versión alfa temprana. Conserva copias de seguridad de tus archivos importantes.',
		yourComputer: 'Tu equipo',
		downloadBtn: 'Descargar',
		signedUpdates:
			'Las actualizaciones firmadas se descargan en segundo plano, salvo con los paquetes .deb y .rpm.',
		allReleases: 'Ver todas las versiones',
		buildFromSource: 'Compilar desde el código fuente',
		copy: 'Copiar',
		copied: 'Copiado',
		copiedSr: 'Comandos copiados al portapapeles',
		sourcePrereq: 'Requiere rustup, además de NASM en Intel y AMD.',
		setupGuide: 'Leer la guía de instalación',
	},
};
