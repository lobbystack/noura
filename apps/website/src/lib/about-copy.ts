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
			'Why we build Noura, an MIT open-source Markdown workspace and shared brain for teams and long-running AI agents, designed to grow through modular plugins.',
		heroHeading: ['Why we’re building', 'Noura.'],
		heroIntro:
			'Teams and AI agents deserve an open workspace they own forever instead of renting their company brain from a closed cloud app. Noura puts notes, tasks, projects, schedules, voice, Chat, and long-running Orbs into one plain Markdown folder on disk.',
		storyHeading: ['Own your company brain', 'for good.'],
		storyParagraphs: [
			'Closed cloud workspaces hold your company knowledge, project history, and agent memory inside proprietary databases. Teams pay rising per-seat bills and metered AI credit fees while losing direct access to their own records. Simple note apps keep files portable, yet break down once a team needs shared tasks, project boards, schedules, call transcripts, and reliable agents.',
			'Most small companies end up splitting daily work across separate accounts for docs, task trackers, calendars, meeting recorders, and AI chat tools. Context scatters across tabs, and every AI assistant works with only a sliver of what is happening.',
			'Noura starts from a small local Rust core for files, search, audio capture, and a clean Markdown editor, and runs everything else as a sandboxed plugin. Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs ship built in today. On that same plugin boundary, Noura is designed to expand over time toward community plugins, custom internal tools, and future native team communication plugins like team chat and calls that save their records as plain Markdown in the same folder.',
			'Because every note, task, project, transcript, and agent memory file stays plain Markdown in one directory, humans and AI share the same live ground truth. Use Chat to work interactively or build and install a new sandboxed plugin offline with zero developer setup, and hand recurring schedules and file triggers to Orbs running inside an OS sandbox.',
		],
		principlesHeading: ['Six beliefs', 'behind every decision.'],
		principlesIntro:
			'Noura starts clean on day one and adapts per folder as your work evolves, keeping every file portable and every agent accountable.',
		principles: [
			{
				title: 'One shared brain you own forever',
				body: 'Every note, task, project, transcript, chat, and agent memory file stays an ordinary Markdown file on your disk. Back it up, version it in Git, or open it in any other editor ten years from now.',
				icon: FileTextIcon,
			},
			{
				title: 'Built-in defaults, designed to expand',
				body: 'Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs ship ready out of the box. Toggle them per folder, add custom internal tools, and grow on a plugin boundary built to welcome future team communication plugins.',
				icon: SlidersHorizontalIcon,
			},
			{
				title: 'Everything beyond the core is a plugin',
				body: 'Files, local search, speech capture, and the Markdown editor form a tiny Rust core. Built-in features run as sandboxed plugins on the exact same permission boundary as third-party plugins and plugins Chat builds for you.',
				icon: PuzzleIcon,
			},
			{
				title: 'Markdown is the native medium for AI',
				body: 'AI reads and writes Markdown directly. Keeping your entire company or personal workspace as plain Markdown in one folder lets Chat and Orbs create tasks, update project briefs, and keep inspectable memory.',
				icon: FolderOpenIcon,
			},
			{
				title: 'Offline-first and private by default',
				body: 'Work completely offline with no account, share an end-to-end encrypted workspace with up to 20 members, or self-host the MIT sync server. Delete the local search cache anytime and Noura rebuilds the exact workspace from disk.',
				icon: HardDriveIcon,
			},
			{
				title: 'MIT open source, zero AI credit tax',
				body: 'Both the desktop app and the sync server are open source under the MIT license. Bring your own API keys or local Ollama models with zero token markup while optional encrypted sync funds ongoing work.',
				icon: Code2Icon,
			},
		],
		aiHeading: ['Interactive Chat and', 'long-running Orbs on your files.'],
		aiIntro:
			'Chat handles live work and builds custom plugins on demand. Orbs run recurring schedules and file watchers in the background. Both work directly on plain Markdown files under clear permissions you control.',
		aiRules: [
			{
				title: 'Shared tools and offline plugin creation',
				body: 'Enable Tasks, Calendar, Transcription, or a custom plugin for a folder, and both your sidebar and your AI gain its tools right away. Describe any tool or app you want in Chat, and Noura writes, compiles offline with zero developer prerequisites, and installs a sandboxed plugin you can use right away.',
			},
			{
				title: 'OS sandboxing and device-signed approvals',
				body: 'Orbs run shell commands inside an OS sandbox with taint tracking and can only call the tools listed in their Markdown file. Before deleting files, stepping outside scope, or contacting a new external site, Noura pauses for your device-signed approval on desktop or mobile.',
			},
			{
				title: 'Your models, two-way MCP, zero markup',
				body: 'Connect keys stored in your OS keychain for 300+ providers, sign in with ChatGPT Plus or Pro, run local Ollama models offline, or disable AI completely for sensitive folders. Reach external tools on demand with outbound Code Mode MCP, or connect trusted external coding agents through Noura’s built-in MCP server.',
			},
		],
		makerHeading: 'Independent and open by design',
		makerBody:
			'Noura is built in Québec, Canada by Lobbystack Inc. The desktop app collects zero analytics and zero crash telemetry, and the website runs no tracking cookies. Our business model stays straightforward: the desktop app and sync server are MIT open source, and optional end-to-end encrypted hosted sync pays for ongoing development.',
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
		ctaHeading: ['Start with an open folder.', 'Own your workspace forever.'],
		ctaBody:
			'Download Noura free for macOS, Windows, or Linux. Local workspaces work offline with no account.',
		ctaDownload: 'Download Noura',
		ctaProduct: 'Explore product',
		ctaGithub: 'View on GitHub',
	},
	fr: {
		title: 'À propos de Noura : mission et vision d’un espace ouvert',
		description:
			'Pourquoi nous bâtissons Noura, un espace Markdown libre sous licence MIT conçu comme cerveau partagé pour les équipes et les agents IA autonomes.',
		heroHeading: ['Pourquoi nous bâtissons', 'Noura.'],
		heroIntro:
			'Les équipes et les agents IA méritent un espace de travail ouvert qui leur appartient pour toujours, plutôt que de louer le cerveau de leur entreprise dans un nuage fermé. Noura réunit notes, tâches, projets, horaires, voix, Chat et Orbs autonomes dans un seul dossier Markdown sur votre disque.',
		storyHeading: ['Possédez le cerveau de votre', 'entreprise pour de bon.'],
		storyParagraphs: [
			'Les suites infonuagiques fermées enferment le savoir de votre entreprise, l’historique des projets et la mémoire de vos agents dans des bases propriétaires. Les équipes paient des factures croissantes par siège et des crédits IA mesurés tout en perdant la maîtrise directe de leurs dossiers. Les simples apps de notes gardent des fichiers portables, mais montrent vite leurs limites dès qu’une équipe a besoin de tâches partagées, de tableaux, d’horaires, de transcriptions et d’agents fiables.',
			'La plupart des petites entreprises finissent par disperser leur quotidien dans des comptes séparés pour les documents, le suivi des tâches, les calendriers, l’enregistrement des réunions et les clavardages IA. Le contexte se fragmente d’un onglet à l’autre, et chaque assistant IA ne voit qu’une fraction du travail réel.',
			'Noura repose sur un petit cœur local en Rust pour les fichiers, la recherche, la capture audio et un éditeur Markdown épuré, puis fait tourner tout le reste en extension isolée. Tâches, Projets, Calendrier, Graphe, Dictée, Transcription, Chat et Orbs sont livrés d’emblée aujourd’hui. Sur cette même base d’extensions, Noura est conçu pour s’étendre au fil du temps vers des extensions de la communauté, des outils internes sur mesure et, à terme, des extensions natives de communication d’équipe comme le clavardage et les appels enregistrés en Markdown dans le même dossier.',
			'Comme chaque note, tâche, projet, transcription et fichier de mémoire d’agent reste en Markdown ordinaire dans un seul répertoire, les humains et l’IA partagent la même source de vérité. Utilisez le Chat pour travailler en direct ou créer et installer hors ligne une nouvelle extension isolée sans outillage de développement, et confiez les routines planifiées ou déclenchées par fichiers aux Orbs exécutés en bac à sable système.',
		],
		principlesHeading: ['Six principes', 'derrière chaque choix.'],
		principlesIntro:
			'Noura reste clair dès le premier jour et s’adapte par dossier au fil de vos besoins, en gardant chaque fichier portable et chaque agent sous votre contrôle.',
		principles: [
			{
				title: 'Un cerveau partagé qui vous appartient',
				body: 'Chaque note, tâche, projet, transcription, conversation et mémoire d’agent demeure un fichier Markdown ordinaire sur votre disque. Sauvegardez-le, versionnez-le dans Git ou ouvrez-le ailleurs dans dix ans.',
				icon: FileTextIcon,
			},
			{
				title: 'Des outils prêts d’emblée, conçus pour grandir',
				body: 'Tâches, Projets, Calendrier, Graphe, Dictée, Transcription, Chat et Orbs fonctionnent dès l’installation. Activez-les par dossier, ajoutez vos outils internes et profitez d’une base pensée pour accueillir à terme des extensions de communication d’équipe.',
				icon: SlidersHorizontalIcon,
			},
			{
				title: 'Tout ce qui dépasse le cœur est une extension',
				body: 'Les fichiers, la recherche locale, la capture vocale et l’éditeur Markdown forment un petit cœur en Rust. Les outils intégrés tournent comme extensions isolées sous le même modèle de permissions que les extensions tierces ou celles bâties par le Chat.',
				icon: PuzzleIcon,
			},
			{
				title: 'Le Markdown est le langage naturel de l’IA',
				body: 'L’IA lit et écrit le Markdown directement. Garder tout l’espace de votre entreprise ou votre second cerveau en Markdown dans un seul dossier permet au Chat et aux Orbs de créer des tâches, mettre à jour vos projets et garder une mémoire vérifiable.',
				icon: FolderOpenIcon,
			},
			{
				title: 'Hors ligne et privé par défaut',
				body: 'Travaillez complètement hors ligne sans compte, partagez un espace chiffré de bout en bout jusqu’à 20 membres ou auto-hébergez le serveur MIT. Supprimez le cache de recherche local à tout moment\u00a0: Noura reconstruit l’état exact depuis vos fichiers.',
				icon: HardDriveIcon,
			},
			{
				title: 'Libre sous licence MIT, zéro taxe IA',
				body: 'L’application de bureau comme le serveur de synchronisation sont libres sous licence MIT. Branchez vos clés API ou Ollama sans aucune marge sur les jetons pendant que la synchronisation chiffrée hébergée finance la suite.',
				icon: Code2Icon,
			},
		],
		aiHeading: [
			'Chat interactif et Orbs autonomes',
			'directement sur vos fichiers.',
		],
		aiIntro:
			'Le Chat vous accompagne en direct et bâtit des extensions sur demande. Les Orbs prennent en charge les horaires récurrents et la surveillance de dossiers en arrière-plan. Tous deux agissent sur du Markdown ordinaire selon des permissions que vous maîtrisez.',
		aiRules: [
			{
				title: 'Outils partagés et création d’extensions hors ligne',
				body: 'Activez Tâches, Calendrier, Transcription ou une extension personnalisée dans un dossier, et votre barre latérale comme votre IA gagnent aussitôt ces outils. Décrivez n’importe quel outil ou module dans le Chat\u00a0: Noura écrit, compile hors ligne sans prérequis développeur et installe une extension isolée, prête à l’emploi.',
			},
			{
				title: 'Bac à sable système et approbations signées',
				body: 'Les Orbs lancent leurs commandes dans un bac à sable système avec suivi de contamination et n’appellent que les outils autorisés dans leur fichier Markdown. Avant de supprimer des fichiers, de sortir du périmètre ou de joindre un nouveau site externe, Noura attend votre approbation signée sur ordinateur ou téléphone.',
			},
			{
				title: 'Vos modèles, MCP bidirectionnel, zéro marge',
				body: 'Branchez des clés rangées dans le trousseau du système pour plus de 300 fournisseurs, utilisez ChatGPT Plus ou Pro, exécutez Ollama hors ligne ou coupez l’IA dans vos dossiers sensibles. Joignez vos outils externes à la demande via Code Mode MCP, ou reliez vos agents de code de confiance au serveur MCP intégré.',
			},
		],
		makerHeading: 'Indépendant et ouvert par conception',
		makerBody:
			'Noura est conçu au Québec, Canada, par Lobbystack Inc. L’application de bureau ne collecte aucune télémétrie ni aucun rapport de plantage, et le site n’utilise aucun témoin de suivi. Notre modèle d’affaires reste clair\u00a0: l’application et le serveur de synchronisation sont libres sous licence MIT, et la synchronisation chiffrée hébergée finance le développement continu.',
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
		ctaHeading: [
			'Commencez avec un dossier ouvert.',
			'Gardez votre espace pour toujours.',
		],
		ctaBody:
			'Téléchargez Noura gratuitement sur macOS, Windows ou Linux. Les espaces locaux fonctionnent hors ligne sans compte.',
		ctaDownload: 'Télécharger Noura',
		ctaProduct: 'Explorer le produit',
		ctaGithub: 'Voir sur GitHub',
	},
	es: {
		title: 'Acerca de Noura: misión y visión de espacio abierto',
		description:
			'Por qué creamos Noura, un espacio Markdown de código abierto MIT pensado como cerebro compartido para equipos y agentes de IA autónomos.',
		heroHeading: ['Por qué creamos', 'Noura.'],
		heroIntro:
			'Los equipos y los agentes de IA merecen un espacio de trabajo abierto que les pertenezca para siempre en lugar de alquilar el cerebro de su empresa en una nube cerrada. Noura reúne notas, tareas, proyectos, agendas, voz, Chat y Orbs autónomos en una sola carpeta Markdown en tu disco.',
		storyHeading: ['Conserva el cerebro de tu', 'empresa para siempre.'],
		storyParagraphs: [
			'Los espacios cerrados en la nube encierran el conocimiento de tu empresa, el historial de proyectos y la memoria de tus agentes en bases de datos propietarias. Los equipos pagan cuotas crecientes por usuario y créditos de IA medidos mientras pierden acceso directo a sus propios registros. Las apps simples de notas mantienen los archivos portables, pero se quedan cortas cuando un equipo necesita tareas compartidas, tableros, calendarios, transcripciones y agentes confiables.',
			'La mayoría de las empresas pequeñas acaban repartiendo su trabajo diario entre cuentas separadas para documentos, tareas, calendarios, grabaciones de reuniones y chats de IA. El contexto se fragmenta entre pestañas y cada asistente de IA solo ve una pequeña parte de lo que ocurre.',
			'Noura parte de un núcleo local ligero en Rust para archivos, búsqueda, captura de voz y un editor Markdown limpio, y ejecuta todo lo demás como un plugin aislado. Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs vienen incluidos hoy. Sobre esa misma base de plugins, Noura está diseñado para crecer con plugins de la comunidad, herramientas internas propias y futuros plugins nativos de comunicación en equipo, como chat y llamadas guardados como Markdown plano en la misma carpeta.',
			'Como cada nota, tarea, proyecto, transcripción y archivo de memoria de agente queda en Markdown plano dentro de un solo directorio, las personas y la IA comparten la misma fuente de verdad. Usa el Chat para trabajar en directo o compilar sin conexión un plugin aislado sin requisitos técnicos, y delega horarios recurrentes o carpetas vigiladas a Orbs que corren dentro de un entorno aislado del sistema.',
		],
		principlesHeading: ['Seis principios', 'detrás de cada decisión.'],
		principlesIntro:
			'Noura empieza limpio desde el primer día y se adapta por carpeta a medida que cambia tu trabajo, manteniendo cada archivo portable y cada agente bajo tu control.',
		principles: [
			{
				title: 'Un cerebro compartido que es tuyo para siempre',
				body: 'Cada nota, tarea, proyecto, transcripción, chat y memoria de agente sigue siendo un archivo Markdown normal en tu disco. Respáldalo, llévalo en Git o ábrelo en cualquier otro editor dentro de diez años.',
				icon: FileTextIcon,
			},
			{
				title: 'Listo de fábrica y pensado para crecer',
				body: 'Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción, Chat y Orbs vienen listos desde el inicio. Actívalos por carpeta, suma herramientas internas y crece sobre una base preparada para futuros plugins de comunicación en equipo.',
				icon: SlidersHorizontalIcon,
			},
			{
				title: 'Todo más allá del núcleo es un plugin',
				body: 'Los archivos, la búsqueda local, la captura de voz y el editor Markdown forman un pequeño núcleo en Rust. Las herramientas integradas corren como plugins aislados bajo los mismos permisos que los plugins de terceros y los que crea el Chat.',
				icon: PuzzleIcon,
			},
			{
				title: 'Markdown es el medio nativo de la IA',
				body: 'La IA lee y escribe Markdown directamente. Mantener toda tu empresa o tu segundo cerebro como Markdown plano en una carpeta permite a Chat y Orbs crear tareas, actualizar documentos y guardar memoria verificable.',
				icon: FolderOpenIcon,
			},
			{
				title: 'Sin conexión y privado por defecto',
				body: 'Trabaja sin conexión y sin cuenta, comparte un espacio cifrado de extremo a extremo hasta para 20 miembros o autoaloja el servidor MIT. Borra la caché local de búsqueda cuando quieras y Noura reconstruye el estado exacto desde tus archivos.',
				icon: HardDriveIcon,
			},
			{
				title: 'Código abierto MIT, sin recargo por créditos de IA',
				body: 'Tanto la aplicación de escritorio como el servidor de sincronización tienen licencia MIT. Conecta tus propias claves API u Ollama con cero recargo por tokens mientras la sincronización cifrada alojada financia el desarrollo.',
				icon: Code2Icon,
			},
		],
		aiHeading: [
			'Chat interactivo y Orbs autónomos',
			'directo en tus archivos.',
		],
		aiIntro:
			'El Chat resuelve el trabajo en directo y crea plugins a medida bajo demanda. Los Orbs atienden horarios recurrentes y vigilancia de carpetas en segundo plano. Ambos operan sobre Markdown plano bajo permisos claros que tú controlas.',
		aiRules: [
			{
				title: 'Herramientas compartidas y plugins creados sin conexión',
				body: 'Activa Tareas, Calendario, Transcripción o un plugin propio en una carpeta, y tanto tu barra lateral como tu IA obtienen esas herramientas al instante. Describe cualquier herramienta o app que necesites en el Chat y Noura escribe, compila sin conexión ni configuración de desarrollo e instala un plugin aislado, listo para usar.',
			},
			{
				title: 'Entorno aislado del sistema y aprobaciones firmadas',
				body: 'Los Orbs ejecutan comandos dentro de un entorno aislado del sistema con rastreo de riesgo y solo llaman las herramientas listadas en su archivo Markdown. Antes de borrar archivos, salir del alcance o contactar un sitio nuevo, Noura espera tu aprobación firmada desde escritorio o móvil.',
			},
			{
				title: 'Tus modelos, MCP bidireccional, cero margen',
				body: 'Conecta claves guardadas en el llavero del sistema para más de 300 proveedores, inicia sesión con ChatGPT Plus o Pro, corre Ollama sin conexión o apaga la IA en carpetas sensibles. Accede a herramientas externas bajo demanda con Code Mode MCP saliente, o conecta agentes de código de confianza al servidor MCP integrado.',
			},
		],
		makerHeading: 'Independiente y abierto por diseño',
		makerBody:
			'Noura se construye en Quebec, Canadá, por Lobbystack Inc. La aplicación de escritorio no recopila analíticas ni reportes de fallos, y el sitio web funciona sin cookies de rastreo. Nuestro modelo es claro: la aplicación y el servidor de sincronización son de código abierto MIT, y la sincronización cifrada alojada opcional financia el trabajo continuo.',
		makerMeta: [
			{ label: 'Licencia', value: 'MIT (app y servidor de sincronización)' },
			{ label: 'Sede', value: 'Quebec, Canadá' },
			{ label: 'Telemetría', value: 'Ninguna en la aplicación' },
			{
				label: 'Contacto',
				value: 'hello@noura.app',
				href: 'mailto:hello@noura.app',
			},
		],
		ctaHeading: ['Empieza con una carpeta abierta.', 'Conserva tu espacio siempre.'],
		ctaBody:
			'Descarga Noura gratis para macOS, Windows o Linux. Los espacios locales funcionan sin conexión y sin cuenta.',
		ctaDownload: 'Descargar Noura',
		ctaProduct: 'Explorar el producto',
		ctaGithub: 'Ver en GitHub',
	},
};
