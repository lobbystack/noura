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
		title: 'Noura: Open-Source Markdown Workspace for Humans & AI',
		description:
			'One MIT open-source Markdown folder for your second brain or company. Extend Noura with plugins and let AI read, write, and organize every file.',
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
		featuresHeading: 'Start with notes. Add any tool you need.',
		featuresIntro:
			'Open a folder and write in a clean Markdown editor right away. Built-in plugins cover tasks, projects, calendar, voice, and AI out of the box, and new plugins can add whatever else you or your company need.',
		exploreProduct: 'Explore product',
		solutionsLabel: 'Solutions',
		features: [
			{
				id: 'organize',
				label: 'Organize',
				title: 'Built-in plugins to start with',
				body: 'Tasks, Projects, Calendar, Voice, and AI ship ready out of the box. Turn them on per folder to start, and swap or add more as your work grows.',
				part: 'calendar-day',
			},
			{
				id: 'own',
				label: 'Own',
				title: 'Everything stored as plain Markdown',
				body: 'Every note, task, project, and plugin file lives as plain Markdown in a folder you choose. Open, edit, or back it up with any tool you already use.',
				part: 'file-tree',
			},
			{
				id: 'find',
				label: 'Find',
				title: 'Find anything across your folder',
				body: 'Type a word to jump straight to matching notes, tasks, projects, and plugin files across your personal workspace or company folder.',
				part: 'palette',
			},
			{
				id: 'extend',
				label: 'Extend',
				title: 'Extend one app to cover anything',
				body: 'Plugins can add Pomodoro timers, team chat, calls, or custom company tools in the same Markdown folder. You can also connect external tools over MCP.',
				part: 'mcp',
			},
		],
		pluginsHeading: 'Everything is a plugin.',
		pluginsIntro:
			'Your folder and Markdown editor are the core. Tasks, Projects, Calendar, Voice, and AI ship out of the box today. Community, custom, or Orb-built plugins can add Pomodoro timers, team chat, calls, or internal tools that store their data as Markdown in the same folder.',
		pluginPillars: [
			{
				title: 'Built-in tools are the starting point',
				body: 'Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI ship on the exact same plugin system as third-party plugins. Toggle any of them off or swap them per folder.',
			},
			{
				title: 'Grow Noura yourself or with Orbs',
				body: 'Install community plugins, write your own, or have an Orb build a new plugin for your workspace. Once enabled, both your sidebar and your AI share its tools immediately.',
			},
			{
				title: 'Every plugin saves plain Markdown',
				body: 'A Pomodoro timer, team chat, calls, or a custom company tool can all store their data as Markdown in your folder. Turn a plugin off and its files stay intact.',
			},
		],
		aiHeading: 'Everything is Markdown. AI is great at Markdown.',
		aiIntro:
			'Your second brain or company lives in plain Markdown, so AI can create and assign tasks, write documentation, update projects, and save what you want it to remember. In Auto, Noura asks before deleting a file, stepping outside the task’s scope, or acting on a new site.',
		aiCards: [
			{
				id: 'providers',
				title: 'Bring your own AI',
				body: 'Connect keys for 300+ providers, run local models via Ollama, or sign in with ChatGPT Plus or Pro. Any model can work straight on your Markdown files. Web search needs no key, answers cite their sources, and keys stay in your OS credential store.',
				href: '/product/ai/',
				linkLabel: 'Explore AI',
			},
			{
				id: 'orbs',
				title: 'Orbs run routines and build plugins',
				body: 'Define an Orb in a Markdown file to run on a schedule, after a meeting, or from Orbs Home, limited to the tools you list. Orbs can also help you customize Noura by building new plugins for your workspace.',
				href: '/product/orbs/',
				linkLabel: 'Explore Orbs',
			},
			{
				id: 'mcp',
				title: 'Connect external tools via MCP',
				body: 'Point Claude Desktop, Cursor, or any MCP client at your Markdown workspace so external agents can read notes, create tasks, and update projects. MCP runs without prompts, so connect tools you trust.',
				href: '/product/mcp/',
				linkLabel: 'Explore MCP',
			},
		],
		privacyHeading: 'The open brain for your life or company.',
		privacyIntro:
			'Proprietary clouds and closed-format databases lock your personal notes and company knowledge inside someone else’s system. Noura keeps your work in plain Markdown files on your computer, needs no account, and publishes every line of code under the MIT license.',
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
					'Noura is an MIT open-source, local-first workspace for your personal second brain or your company. Everything lives as plain Markdown files in a folder you choose, so AI can work across your entire workspace directly. Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI ship built in as plugins, and community, custom, or Orb-built plugins can add Pomodoro timers, team chat, calls, or custom internal tools in the same folder.',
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
					'Yes. Because your workspace lives as plain Markdown in one folder, AI in chat can read your notes, tasks, and projects, create and assign tasks, write documentation, and save what you want it to remember. It sends what it reads to the provider you chose. New chats start in Auto, where edits inside the task’s scope run while Noura asks before deleting a file, stepping outside that scope, or acting on a new site. Turn on Ask before the AI changes your workspace on the AI plugin’s page in Settings > Plugins to confirm every change. An Orb can only call the tools its file lists, for routines or when helping build a new plugin. External tools connected through MCP run without prompts when they read or edit your folder, so connect ones you trust.',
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
		title: 'Noura : espace de travail Markdown libre pour humains et IA',
		description:
			'Un dossier Markdown libre (MIT) pour votre second cerveau ou votre entreprise. Étendez Noura avec des extensions et laissez l’IA travailler sur vos fichiers.',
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
		featuresHeading:
			'Commencez par les notes. Ajoutez les outils qu’il vous faut.',
		featuresIntro:
			'Ouvrez un dossier et écrivez aussitôt dans un éditeur Markdown épuré. Les extensions intégrées couvrent tâches, projets, calendrier, voix et IA dès le départ, et d’autres extensions peuvent ajouter tout ce dont vous ou votre entreprise avez besoin.',
		exploreProduct: 'Explorer le produit',
		solutionsLabel: 'Solutions',
		features: [
			{
				id: 'organize',
				label: 'Organiser',
				title: 'Des extensions intégrées pour démarrer',
				body: 'Tâches, Projets, Calendrier, Voix et IA sont prêts dès l’installation. Activez-les par dossier pour commencer, puis remplacez-les ou ajoutez-en d’autres.',
				part: 'calendar-day',
			},
			{
				id: 'own',
				label: 'Posséder',
				title: 'Tout reste en Markdown ordinaire',
				body: 'Notes, tâches, projets et fichiers d’extensions vivent en Markdown dans le dossier de votre choix. Vous pouvez l’ouvrir, le modifier ou le sauvegarder avec vos outils habituels.',
				part: 'file-tree',
			},
			{
				id: 'find',
				label: 'Retrouver',
				title: 'Cherchez dans tout votre dossier',
				body: 'Tapez un mot pour accéder aussitôt aux notes, tâches, projets et fichiers d’extensions dans votre espace personnel ou celui de votre entreprise.',
				part: 'palette',
			},
			{
				id: 'extend',
				label: 'Étendre',
				title: 'Une application extensible à volonté',
				body: 'Des extensions peuvent ajouter un minuteur Pomodoro, un clavardage d’équipe, des appels ou des outils internes dans le même dossier Markdown. Connectez aussi des outils externes via MCP.',
				part: 'mcp',
			},
		],
		pluginsHeading: 'Tout est une extension.',
		pluginsIntro:
			'Votre dossier et l’éditeur Markdown forment le cœur. Tâches, Projets, Calendrier, Voix et IA sont fournis d’emblée. Des extensions communautaires, maison ou créées avec des Orbs peuvent ajouter un minuteur Pomodoro, un clavardage d’équipe, des appels ou des outils internes enregistrés en Markdown dans le même dossier.',
		pluginPillars: [
			{
				title: 'Les outils intégrés sont le point de départ',
				body: 'Tâches, Projets, Calendrier, Dictée, Transcription et IA utilisent exactement le même système que les extensions tierces. Désactivez-les ou remplacez-les par dossier.',
			},
			{
				title: 'Faites grandir Noura vous-même ou avec les Orbs',
				body: 'Installez des extensions de la communauté, écrivez les vôtres ou demandez à un Orb d’en bâtir une nouvelle pour votre espace. Dès qu’une extension est active, votre barre latérale et votre IA partagent ses outils.',
			},
			{
				title: 'Chaque extension écrit en Markdown',
				body: 'Un minuteur Pomodoro, un clavardage d’équipe, des appels ou un outil interne peuvent enregistrer leurs données en Markdown dans votre dossier. Désactivez une extension et ses fichiers restent intacts.',
			},
		],
		aiHeading: 'Tout est en Markdown. L’IA maîtrise le Markdown.',
		aiIntro:
			'Votre second cerveau ou votre entreprise vit en Markdown ordinaire, ce qui permet à l’IA de créer et d’assigner des tâches, de rédiger de la documentation, de mettre à jour des projets et de retenir ce qui compte. En mode Auto, Noura demande avant de supprimer un fichier, de sortir du périmètre prévu ou d’agir sur un nouveau site.',
		aiCards: [
			{
				id: 'providers',
				title: 'Utilisez votre propre IA',
				body: 'Branchez vos clés pour plus de 300 fournisseurs, lancez des modèles locaux avec Ollama ou connectez votre forfait ChatGPT Plus ou Pro. Chaque modèle travaille directement sur vos fichiers Markdown. La recherche web ne demande aucune clé, les réponses citent leurs sources et vos clés restent dans le trousseau du système.',
				href: '/fr/product/ai/',
				linkLabel: 'Explorer l’IA',
			},
			{
				id: 'orbs',
				title: 'Des Orbs pour vos routines et vos extensions',
				body: 'Décrivez un Orb dans un fichier Markdown pour le lancer selon un horaire, après une réunion ou depuis l’accueil des Orbs, limité aux outils listés. Les Orbs peuvent aussi personnaliser Noura en bâtissant de nouvelles extensions pour votre espace.',
				href: '/fr/product/orbs/',
				linkLabel: 'Explorer les Orbs',
			},
			{
				id: 'mcp',
				title: 'Branchez vos outils externes via MCP',
				body: 'Pointez Claude Desktop, Cursor ou tout client MCP vers votre espace Markdown pour que vos agents lisent vos notes, créent des tâches et mettent à jour vos projets. MCP agit sans confirmation, donc ne connectez que des outils de confiance.',
				href: '/fr/product/mcp/',
				linkLabel: 'Explorer MCP',
			},
		],
		privacyHeading: 'Le cerveau ouvert pour votre vie ou votre entreprise.',
		privacyIntro:
			'Les nuages propriétaires et les bases de données fermées enferment vos notes personnelles et le savoir de votre entreprise. Noura garde votre travail en fichiers Markdown ordinaires sur votre ordinateur, fonctionne sans compte et publie tout son code sous licence MIT.',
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
					'Noura est un espace de travail local et libre sous licence MIT pour votre second cerveau ou votre entreprise. Tout vit en fichiers Markdown ordinaires dans un dossier de votre choix, ce qui permet à l’IA de travailler directement dans tout votre espace. Tâches, Projets, Calendrier, Dictée, Transcription et IA sont intégrés sous forme d’extensions, et des extensions communautaires, maison ou créées avec des Orbs peuvent ajouter un minuteur Pomodoro, un clavardage d’équipe, des appels ou des outils internes dans le même dossier.',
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
					'Oui. Comme tout votre espace vit en Markdown ordinaire dans un seul dossier, l’IA en clavardage peut lire vos notes, tâches et projets, créer et assigner des tâches, rédiger de la documentation et enregistrer ce que vous voulez qu’elle retienne. Elle envoie ce qu’elle lit au fournisseur que vous avez choisi. Les nouveaux clavardages démarrent en mode Auto, où les modifications dans le périmètre de la tâche s’exécutent tandis que Noura demande avant de supprimer un fichier, de sortir de ce périmètre ou d’agir sur un nouveau site. Activez l’option Ask before the AI changes your workspace dans la page de l’extension IA (Paramètres > Extensions) pour confirmer chaque modification. Un Orb ne peut appeler que les outils listés dans son fichier, pour vos routines ou pour vous aider à bâtir une nouvelle extension. Les outils externes branchés via MCP agissent sans confirmation sur votre dossier, donc ne connectez que des outils de confiance.',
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
	es: {
		title: 'Noura: espacio de trabajo Markdown abierto para personas e IA',
		description:
			'Una carpeta Markdown de código abierto (MIT) para tu segundo cerebro o tu empresa. Amplía Noura con plugins y deja que la IA lea, escriba y organice tus archivos.',
		ogImageAlt:
			'La aplicación Noura con una nota abierta en el editor Markdown',
		heroHeading: ['El espacio de trabajo abierto', 'para personas e IA.'],
		heroIntro:
			'Empieza a escribir en un editor Markdown limpio y activa Tareas, Proyectos, Calendario, Voz e IA como plugins por carpeta. Todo queda en archivos normales en tu equipo, con código abierto bajo licencia MIT.',
		downloadFor: (p) => `Descargar para ${p}`,
		downloadGeneric: 'Descargar Noura',
		starGithub: 'Ver en GitHub',
		firstOpenWarn: (p) =>
			`${p} puede mostrar un aviso la primera vez que abras Noura.`,
		whatToDo: 'Qué hacer',
		featuresHeading: 'Empieza con notas. Añade las herramientas que necesites.',
		featuresIntro:
			'Abre una carpeta y escribe al instante en un editor Markdown limpio. Los plugins integrados cubren tareas, proyectos, calendario, voz e IA de fábrica, y nuevos plugins pueden sumar todo lo demás que tú o tu empresa necesiten.',
		exploreProduct: 'Explorar el producto',
		solutionsLabel: 'Soluciones',
		features: [
			{
				id: 'organize',
				label: 'Organizar',
				title: 'Plugins integrados para empezar',
				body: 'Tareas, Proyectos, Calendario, Voz e IA vienen listos desde el primer día. Actívalos por carpeta para empezar, y cámbialos o añade más a medida que crece tu trabajo.',
				part: 'calendar-day',
			},
			{
				id: 'own',
				label: 'Controlar',
				title: 'Todo guardado en Markdown plano',
				body: 'Cada nota, tarea, proyecto y archivo de plugin vive en Markdown plano dentro de la carpeta que elijas. Ábrelo, edítalo o haz copias de seguridad con cualquier herramienta que ya uses.',
				part: 'file-tree',
			},
			{
				id: 'find',
				label: 'Encontrar',
				title: 'Encuentra cualquier cosa en tu carpeta',
				body: 'Escribe una palabra para ir directo a las notas, tareas, proyectos y archivos de plugins que coincidan en tu espacio personal o en la carpeta de tu empresa.',
				part: 'palette',
			},
			{
				id: 'extend',
				label: 'Ampliar',
				title: 'Amplía una sola app para cubrir todo',
				body: 'Los plugins pueden añadir temporizadores Pomodoro, chat de equipo, llamadas o herramientas internas de empresa en la misma carpeta Markdown. También puedes conectar herramientas externas por MCP.',
				part: 'mcp',
			},
		],
		pluginsHeading: 'Todo es un plugin.',
		pluginsIntro:
			'Tu carpeta y el editor Markdown son el núcleo. Tareas, Proyectos, Calendario, Voz e IA vienen incluidos hoy. Los plugins de la comunidad, propios o creados con Orbs pueden añadir temporizadores Pomodoro, chat de equipo, llamadas o herramientas internas que guardan sus datos como Markdown en la misma carpeta.',
		pluginPillars: [
			{
				title: 'Las herramientas integradas son el punto de partida',
				body: 'Tareas, Proyectos, Calendario, Dictado, Transcripción de reuniones e IA usan exactamente el mismo sistema que los plugins de terceros. Desactívalos o cámbialos por carpeta.',
			},
			{
				title: 'Haz crecer Noura por tu cuenta o con Orbs',
				body: 'Instala plugins de la comunidad, escribe los tuyos o pídele a un Orb que construya un plugin nuevo para tu espacio. Al activarlo, tu barra lateral y tu IA comparten sus herramientas al instante.',
			},
			{
				title: 'Cada plugin guarda Markdown plano',
				body: 'Un temporizador Pomodoro, un chat de equipo, llamadas o una herramienta interna guardan sus datos como Markdown en tu carpeta. Si apagas un plugin, sus archivos siguen intactos.',
			},
		],
		aiHeading: 'Todo es Markdown. La IA domina el Markdown.',
		aiIntro:
			'Tu segundo cerebro o tu empresa viven en Markdown plano, así que la IA puede crear y asignar tareas, redactar documentación, actualizar proyectos y guardar lo que quieras que recuerde. En modo Auto, Noura pregunta antes de borrar un archivo, salir del alcance de la tarea o actuar en un sitio nuevo.',
		aiCards: [
			{
				id: 'providers',
				title: 'Trae tu propia IA',
				body: 'Conecta claves de más de 300 proveedores, ejecuta modelos locales con Ollama o inicia sesión con ChatGPT Plus o Pro. Cualquier modelo trabaja directo sobre tus archivos Markdown. La búsqueda web no requiere clave, cita sus fuentes y las claves quedan en el gestor de credenciales del sistema.',
				href: '/es/product/ai/',
				linkLabel: 'Explorar IA',
			},
			{
				id: 'orbs',
				title: 'Los Orbs ejecutan rutinas y crean plugins',
				body: 'Define un Orb en un archivo Markdown para que corra según un horario, al terminar una reunión o desde el Inicio de Orbs, limitado a las herramientas que listes. Los Orbs también te ayudan a personalizar Noura creando plugins nuevos para tu espacio.',
				href: '/es/product/orbs/',
				linkLabel: 'Explorar Orbs',
			},
			{
				id: 'mcp',
				title: 'Conecta herramientas externas por MCP',
				body: 'Apunta Claude Desktop, Cursor o cualquier cliente MCP a tu espacio Markdown para que agentes externos lean notas, creen tareas y actualicen proyectos. MCP actúa sin confirmaciones, así que conecta solo herramientas de confianza.',
				href: '/es/product/mcp/',
				linkLabel: 'Explorar MCP',
			},
		],
		privacyHeading: 'El cerebro abierto para tu vida o tu empresa.',
		privacyIntro:
			'Las nubes propietarias y las bases de datos cerradas atrapan tus notas personales y el conocimiento de tu empresa en sistemas ajenos. Noura guarda tu trabajo en archivos Markdown normales en tu equipo, funciona sin cuenta y publica cada línea de código bajo licencia MIT.',
		proofs: [
			{
				title: 'Archivos normales',
				body: 'Abre tu espacio de trabajo en cualquier editor de texto, hoy o dentro de diez años.',
				icon: FileTextIcon,
			},
			{
				title: 'Funciona sin conexión',
				body: 'Lee y edita todo tu trabajo sin conexión a internet.',
				icon: WifiOffIcon,
			},
			{
				title: 'Sin cuenta obligatoria',
				body: 'Instala la aplicación y empieza a escribir. Solo la sincronización pide una cuenta.',
				icon: LaptopIcon,
			},
			{
				title: 'Código abierto',
				body: 'Licencia MIT desde la aplicación de escritorio hasta el servidor de sincronización. Lee el código, cámbialo o compila tu propia versión.',
				icon: Code2Icon,
			},
			{
				title: 'Sincronización cifrada',
				body: 'La sincronización opcional cifra cada archivo en tu equipo antes de subirlo, así que nuestros servidores nunca leen tu espacio.',
				icon: LockIcon,
			},
			{
				title: 'Sin rastreo en la aplicación',
				body: 'La aplicación no envía analíticas ni reportes de fallos. El sitio web cuenta visitas sin cookies.',
				icon: EyeOffIcon,
			},
		],
		faqHeading: 'Preguntas frecuentes.',
		faqMore: '¿Tienes otra duda?',
		faqLink: 'Pregunta en GitHub',
		faqs: [
			{
				question: '¿Qué es Noura?',
				answer:
					'Noura es un espacio de trabajo local y de código abierto (MIT) para tu segundo cerebro o tu empresa. Todo vive en archivos Markdown normales dentro de la carpeta que elijas, para que la IA trabaje directamente en todo tu espacio. Tareas, Proyectos, Calendario, Dictado, Transcripción de reuniones e IA vienen integrados como plugins, y los plugins de la comunidad, propios o creados con Orbs pueden sumar temporizadores Pomodoro, chat de equipo, llamadas o herramientas internas en la misma carpeta.',
			},
			{
				question: '¿Noura es gratis?',
				answer:
					'Sí. La aplicación es gratuita y el código fuente es abierto bajo licencia MIT. La sincronización ofrece un plan gratuito y dos de pago.',
			},
			{
				question: '¿Dónde viven mis datos?',
				answer:
					'En una carpeta en tu equipo. Cada nota, tarea y proyecto es un archivo Markdown normal que puedes respaldar, mover o abrir en cualquier otro editor.',
			},
			{
				question: '¿Cómo funcionan las actualizaciones?',
				answer:
					'Noura busca nuevas versiones en segundo plano y las descarga automáticamente. Cuando está lista, tú eliges cuándo reiniciar. Noura guarda tus borradores abiertos primero y cada actualización va firmada para que tu equipo solo instale versiones oficiales. La excepción es el paquete .deb de Linux, que se actualiza descargando la nueva versión desde esta página.',
			},
			{
				question: '¿Puedo editar mis archivos fuera de Noura?',
				answer:
					'Sí. Edita, mueve o renombra archivos con cualquier aplicación. Noura detecta los cambios y te pide revisar si dos ediciones se solapan.',
			},
			{
				question: '¿La IA puede leer mi espacio de trabajo?',
				answer:
					'Sí. Como todo tu espacio vive en Markdown plano en una carpeta, la IA del chat puede leer tus notas, tareas y proyectos, crear y asignar tareas, escribir documentación y guardar lo que quieras que recuerde. Envía lo que lee al proveedor que elegiste. Los chats nuevos arrancan en modo Auto, donde las ediciones dentro del alcance de la tarea se ejecutan y Noura pregunta antes de borrar un archivo, salir de ese alcance o actuar en un sitio nuevo. Activa Ask before the AI changes your workspace en la página del plugin de IA (Settings > Plugins) para confirmar cada cambio. Un Orb solo puede llamar las herramientas listadas en su archivo, tanto en rutinas como al crear un plugin nuevo. Las herramientas externas conectadas por MCP actúan sin confirmaciones sobre tu carpeta, así que conecta solo herramientas de confianza.',
			},
			{
				question: '¿Necesito una cuenta?',
				answer:
					'No para la aplicación, que funciona sin conexión. La sincronización requiere una cuenta gratuita.',
			},
			{
				question: '¿Puedo sincronizar mi espacio entre dispositivos?',
				answer:
					'Sí. Activa la sincronización cifrada de extremo a extremo para mantener un espacio al día en todos tus equipos y compartirlo con otras personas. El plan Gratis sincroniza un espacio con 100 MB. Estándar suma almacenamiento y miembros, y Plus añade más espacios y archivos más grandes. También puedes alojar el servidor de sincronización por tu cuenta.',
				link: { href: '/es/pricing/', label: 'Ver planes de sincronización' },
			},
			{
				question: '¿Qué sistemas operativos son compatibles?',
				answer:
					'Noura funciona en macOS, Windows y Linux. Descarga el instalador para tu equipo desde esta página.',
			},
		],
		downloadHeading: 'Empieza con una carpeta. Consérvala para siempre.',
		downloadIntro:
			'Noura es gratuito y de código abierto. Instálalo una vez y se actualiza solo cuando sale una nueva versión.',
		downloadSyncLead: '¿Quieres tu espacio en tus otros equipos?',
		downloadSyncLink: 'Añade sincronización cifrada de extremo a extremo',
		alphaNote:
			'Versión alfa temprana. Conserva copias de seguridad de tus archivos importantes.',
		yourComputer: 'Tu equipo',
		downloadBtn: 'Descargar',
		signedUpdates:
			'Las actualizaciones firmadas se descargan en segundo plano, salvo con el paquete .deb.',
		allReleases: 'Ver todas las versiones',
		buildFromSource: 'Compilar desde el código fuente',
		copy: 'Copiar',
		copied: 'Copiado',
		copiedSr: 'Comandos copiados al portapapeles',
		sourcePrereq: 'Requiere rustup, además de NASM en Intel y AMD.',
		setupGuide: 'Leer la guía de instalación',
	},
};
