import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-anytype',
		title:
			'Noura vs. Anytype: Plain Markdown Files, MIT Open Source, and Orbs Beyond Protobuf Objects',
		metaTitle: 'Noura vs. Anytype: Plain Markdown, MIT & Orbs | Noura',
		description:
			'Compare Noura and Anytype on plain Markdown vs. Protobuf/CRDTs, MIT vs. ASAL 1.0 licensing, E2EE sync, MCP, offline transcription, 2026 pricing, and Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Anytype built one of the strongest local-first, end-to-end encrypted object workspaces available, backed by peer-to-peer sync and an official MCP server. Noura shares that local-first encryption goal while taking a simpler, fully MIT-licensed path: ordinary Markdown files in one folder on disk, native Rust speed, built-in offline transcription, and persistent Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-anytype.webp',
			alt: 'Noura vs. Anytype comparison graphic showing the Noura and Anytype app icons side by side',
			caption:
				'Anytype organizes encrypted local spaces around Protobuf objects, types, and relations. Noura keeps notes, tasks, projects, calendar items, transcripts, and agent memory as plain Markdown files in one folder.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'anytype-strengths-and-tradeoffs',
				heading:
					'What Anytype gets right, and where Protobuf storage creates friction',
				paragraphs: [
					'Anytype deserves credit for taking privacy and offline ownership seriously from day one. Its Cure53-audited any-sync engine encrypts spaces end to end, supports local-network peer-to-peer sync, and can be self-hosted. The core app has no feature paywalls, runs across macOS, Windows, Linux, iOS, and Android, includes Direct and Space Multi-Chats for collaboration, and ships an official MCP server (@anyproto/anytype-mcp) so external AI tools can query a local Anytype instance.',
					'The main trade-off sits underneath the interface. Anytype stores your workspace as binary Protobuf records and CRDT logs inside an internal datastore. You cannot point Git, VS Code, Neovim, grep, or a shell script at your notes on disk and edit them live. Exporting to Markdown produces static snapshots that drop Anytype’s typed relations, Sets, and dynamic views.',
					'Modeling daily work inside Anytype also brings a steeper ramp than writing in folders. Before a workspace feels organized, you have to learn Objects, Object Types, Relations, Sets, Collections, and layout widgets. On larger spaces, Anytype’s Electron and TypeScript desktop frontend (anytype-ts) talking to its Go middleware (anytype-heart) can feel noticeably heavier than a pure native app.',
				],
				figure: {
					src: '/blog/apps/anytype.webp',
					alt: 'Anytype desktop interface showing the Private Space sidebar, a Plant Database gallery set, and an open Golden pothos object with typed properties',
					caption:
						'Anytype on desktop with its space sidebar, a Gallery Set in the background, and a typed Plant object modal displaying structured properties.',
					width: 1878,
					height: 1048,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading: 'Ordinary Markdown files in one folder on disk',
				paragraphs: [
					'Noura skips binary object stores altogether. Every note, task, project brief, calendar entry, meeting transcript, and AI conversation lives as an ordinary .md file inside a single folder on your drive.',
					'Because the folder is the canonical source of truth, any external tool can inspect or edit your live workspace right away. Commit a project to Git, search across folders with ripgrep, edit a long spec in Neovim or VS Code, or back up the directory with rsync. Unchanged notes stay byte-for-byte identical when opened and closed, and stable object IDs survive file moves and renames in Noura or your file manager.',
					'Noura keeps a local SQLite database for fast full-text search, strictly outside the workspace folder as a disposable cache. Delete every index.sqlite file on disk and Noura rebuilds the exact same state from your plain Markdown files.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every note, task, project brief, calendar entry, and transcript in Noura lives as an ordinary Markdown file in one folder you control.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'license-and-native-rust',
				heading: 'Unsplit MIT open source and native Rust desktop speed',
				paragraphs: [
					'Anytype is often called open source in passing, though its actual license is split. The any-sync synchronization protocol is published under the MIT license, while Anytype’s official clients and middleware (anytype-ts and anytype-heart) use the Any Source Available License 1.0 (ASAL 1.0). ASAL 1.0 restricts commercial use and redistribution, which means the official desktop and mobile apps are source-available rather than OSI-approved open source.',
					'Noura publishes both its native Rust desktop application and its official end-to-end encrypted sync server under the MIT license with no split terms. Individuals, teams, and companies can audit, fork, self-host, or build commercial workflows on top of the codebase without hitting a source-available boundary.',
					'The desktop client is compiled in Rust with egui via eframe instead of wrapping Chromium in Electron. Cold startup stays quick, scrolling large folders stays responsive, and memory usage stays modest even when you keep multiple views open.',
				],
			},
			{
				id: 'plugins-tasks-and-transcription',
				heading:
					'Built-in Tasks, Projects, Calendar, and offline transcription as Wasm plugins',
				paragraphs: [
					'Anytype lets you assemble task trackers or schedules out of custom Object Types and Sets, yet it has no built-in offline audio dictation or meeting transcription and no sandboxed third-party plugin runtime for adding native views.',
					'Noura keeps a small Rust core for files, search, the WYSIWYG Markdown editor, and the local speech kernel. Every workflow beyond notes runs as an optional, replaceable WebAssembly plugin inside Wasmtime on the same capability boundary exposed to third-party Rust and TypeScript plugins. Toggle what each folder needs in Settings > Plugins:',
				],
				bullets: [
					'Tasks provides Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links to workspace notes.',
					'Projects organizes multi-step work across Board, List, and Files views backed by the same plain Markdown folder.',
					'Calendar displays month, week, and day grids alongside dated tasks without hand-building Set filters.',
					'Dictation and Meeting Transcription capture microphone or system audio locally offline and save clean Markdown transcripts directly into your folder with zero cloud audio upload.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura native Tasks plugin showing Today, Next 7 days, All, and My lists views inside the Rust desktop app',
					caption:
						'Noura Tasks runs as a first-party WebAssembly plugin with native desktop views stored as ordinary Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-anytype-mcp',
				heading: 'Long-running Orbs on plain files vs. @anyproto/anytype-mcp',
				paragraphs: [
					'Anytype ships an official MCP server (@anyproto/anytype-mcp) that bridges clients like Claude Desktop or Cursor to your running Anytype app through its local API. That is a solid way for an interactive chat session to search spaces or read objects without uploading your vault to a third-party server. Still, external agents depend on the Anytype desktop app running as an API bridge, and Anytype does not include built-in autonomous agents.',
					'Noura works with external tools in two ways: connect Claude, Cursor, or another client through local noura mcp over the same Rust services Noura uses, or let coding agents read and edit the plain Markdown folder directly on disk even when the app is closed.',
					'On top of that, Noura includes Orbs: long-running agents defined in plain Markdown files that keep persistent Markdown memory right inside your workspace folder. An Orb can run on demand, on a recurring schedule, or when a workspace event fires (for example, summarizing a meeting transcript and drafting follow-up tasks as soon as recording stops).',
					'Permission checks live in the Rust runtime rather than trusting a prompt to behave. Signed per-device Grants cap which folders, tools, and network hosts an Orb can reach. Whenever a run reads untrusted input from the web, a shared edit, or a tool response, Noura enforces the Rule of Two and pauses outbound network calls before local text can leave your machine. Orbs work with BYOK API keys, ChatGPT sign-in, or local Ollama models.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura Orbs execute scheduled and event-driven routines directly on your Markdown folder, storing memory in plain files under signed Grants and Rule of Two protection.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'sync-pricing-and-platforms',
				heading: '2026 pricing, encrypted sync, and platform coverage',
				paragraphs: [
					'Both products let you use the desktop app offline for $0 and charge mainly for hosted encrypted sync storage. Anytype’s Free tier includes 100 MB of remote backup and up to 10 shared channels. Paid tiers scale through Plus (about $4/mo billed yearly or $5/mo monthly for 1 GB), Pro (about $8/mo yearly or $10/mo monthly for 10 GB), Ultra (about $16/mo yearly or $20/mo monthly for 100 GB), and Business (around €20/editor/mo). Self-hosting an any-sync node avoids cloud storage fees.',
					'Noura’s hosted end-to-end encrypted sync matches the entry tiers closely: Free ($0, 100 MB, 1 workspace, up to 4 members), Standard ($4/mo billed yearly or $5/mo monthly, 1 GB, up to 20 members), and Plus ($8/mo billed yearly or $10/mo monthly, 10 GB, 10 workspaces, up to 20 members). You can also self-host Noura’s MIT-licensed sync server on SQLite or PostgreSQL for $0.',
					'Platform support is the main gap to weigh today. Anytype already ships mature iOS and Android apps alongside macOS, Windows, and Linux, plus P2P local-network sync and built-in Multi-Chats. Noura runs natively on macOS, Windows, and Linux today, with iOS and Android apps ahead on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. Anytype',
				paragraphs: [
					'Both apps encrypt synced data end to end and run offline without an account. They differ on file format, license terms, desktop runtime, voice transcription, and autonomous agents.',
				],
				table: {
					headers: ['Capability', 'Noura', 'Anytype'],
					rows: [
						[
							'License & source',
							'Unsplit MIT open source (desktop app and sync server)',
							'Split: any-sync protocol is MIT; official clients/middleware (anytype-ts, anytype-heart) are source-available (ASAL 1.0)',
						],
						[
							'Storage format',
							'Plain Markdown (.md) files in one folder; disposable external SQLite cache',
							'Binary Protobuf + CRDT local store; Markdown export drops relations and dynamic views',
						],
						[
							'External editors & Git',
							'Live editing in VS Code, Neovim, Git, and CLI tools; unchanged notes stay byte-for-byte identical',
							'No live .md folder editing on disk; requires manual export for plain text',
						],
						[
							'Desktop runtime',
							'Native Rust + egui (eframe) binary',
							'Electron / TypeScript frontend (anytype-ts) + Go middleware (anytype-heart)',
						],
						[
							'Encryption & sync',
							'Zero-knowledge E2EE hosted sync or MIT self-hosted server (SQLite/PostgreSQL)',
							'Cure53-audited any-sync E2EE, P2P/local network sync, and self-hostable sync nodes',
						],
						[
							'2026 pricing',
							'Free unlimited desktop; hosted E2EE $0 Free (100 MB), $4/mo yr Standard (1 GB), $8/mo yr Plus (10 GB); $0 MIT self-host',
							'Free $0 (100 MB backup, 10 shared channels); Plus ~$4/mo yr (1 GB); Pro ~$8/mo yr (10 GB); Ultra ~$16/mo yr (100 GB); Business ~€20/editor/mo',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in Wasm plugins: Tasks, Projects (Board, List, Files), and Calendar ready per folder',
							'Built via custom Object Types, Relations, Sets, and Collections; Direct & Space Multi-Chats built in',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription straight to Markdown',
							'None built in',
						],
						[
							'Extensibility',
							'Sandboxed WebAssembly plugins (Rust or TypeScript SDK) on one capability boundary',
							'No third-party plugin runtime; local API for external integrations',
						],
						[
							'AI, MCP & agents',
							'Local noura mcp + direct folder access + built-in Orbs (Markdown memory, schedules/events, Grants, Rule of Two; BYOK, ChatGPT sign-in, Ollama)',
							'Official @anyproto/anytype-mcp local server for external AI clients; no built-in autonomous agents',
						],
						[
							'Platforms',
							'Native macOS, Windows, and Linux (iOS & Android on roadmap)',
							'macOS, Windows, Linux, iOS, and Android',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which workspace fits how you work',
				paragraphs: [
					'Stay with Anytype if you want iOS and Android apps today, peer-to-peer local-network sync, typed object databases with Sets and Galleries, Direct and Space Multi-Chats, or 100 GB hosted tiers.',
					'Choose Noura if you want ordinary Markdown files on disk that work directly with Git and external editors, an unsplit MIT license for both the desktop app and sync server, native Rust desktop responsiveness without Electron overhead, built-in offline dictation and meeting transcription, sandboxed WebAssembly plugins, and persistent Orbs agents governed by signed Grants and the Rule of Two.',
					'To try Noura with your current notes, export a space from Anytype as Markdown, open that folder directly in Noura on macOS, Windows, or Linux, and enable only the plugins you want in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'Anytype stores encrypted local spaces as binary Protobuf + CRDTs and splits its license between MIT (any-sync) and source-available ASAL 1.0 (anytype-ts, anytype-heart); Noura is MIT across both client and server and keeps everything as plain .md files on disk.',
			'Anytype shines if you need mobile apps today, peer-to-peer local sync, typed object databases, and built-in Multi-Chats, while Noura gives you native Rust speed, lower conceptual overhead, sandboxed WebAssembly plugins, and built-in offline dictation and meeting transcription.',
			'Both tools support MCP (@anyproto/anytype-mcp vs. local noura mcp), and Noura adds direct plain-file access plus long-running Orbs with persistent Markdown memory, signed Grants, and Rule of Two checks.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Obsidian',
				href: '/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Logseq',
				href: '/blog/noura-vs-logseq/',
			},
			{
				label: 'Self-host end-to-end encrypted Markdown sync',
				href: '/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Sandboxing AI agents with the Rule of Two',
				href: '/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: 'Is Anytype fully open source like Noura?',
				answer:
					'No. Anytype uses a split license: the any-sync protocol is MIT, while its official clients and middleware (anytype-ts and anytype-heart) use the source-available ASAL 1.0 license, which restricts commercial use and redistribution and is not OSI open source. Noura licenses both its native Rust desktop app and its official sync server under MIT.',
			},
			{
				question: 'Does Anytype store plain Markdown files on disk?',
				answer:
					'No. Anytype stores your space locally as binary Protobuf records and CRDTs. You can export to Markdown, though exporting strips typed relations, Sets, and dynamic views. Noura keeps notes, tasks, projects, calendar items, transcripts, and AI memory directly as plain .md files inside one folder.',
			},
			{
				question:
					'Does Anytype support MCP, and how does Noura compare for AI workflows?',
				answer:
					'Yes. Anytype ships an official MCP server (@anyproto/anytype-mcp) so clients like Claude Desktop or Cursor can search and read objects via Anytype’s local API. Noura provides local noura mcp plus direct plain-file access on disk, and adds built-in Orbs that run on schedules or workspace events with persistent Markdown memory, Grants, and Rule of Two outbound checks using BYOK, ChatGPT sign-in, or Ollama.',
			},
			{
				question: 'How do Anytype and Noura compare on encryption and self-hosting?',
				answer:
					'Both encrypt synced workspace data end to end before upload and support self-hosting at $0 license cost. Anytype uses its Cure53-audited MIT any-sync protocol with P2P and local-network sync. Noura provides an MIT-licensed zero-knowledge sync server running on SQLite or PostgreSQL alongside hosted plans starting at $0 for 100 MB.',
			},
			{
				question: 'Can I move my notes from Anytype to Noura?',
				answer:
					'Yes. Export your Anytype space to Markdown, unzip the files into a folder on your drive, and open that folder directly in Noura. Standard text, headings, and links carry over as plain .md files; Anytype-specific Sets, Relations, and gallery layouts flatten into regular Markdown during export.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-anytype',
		title:
			'Noura vs Anytype : fichiers Markdown, licence MIT et Orbs hors du stockage Protobuf',
		metaTitle: 'Noura vs Anytype : Markdown, licence MIT et Orbs | Noura',
		description:
			'Comparez Noura et Anytype : Markdown contre Protobuf/CRDT, licence MIT contre ASAL 1.0, synchro E2EE, MCP, transcription locale, tarifs 2026 et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Anytype propose l’un des espaces locaux chiffrés de bout en bout les plus complets du marché, avec synchronisation pair-à-pair et serveur MCP officiel. Noura partage cet objectif de chiffrement local en suivant une voie plus directe et intégralement sous licence MIT : des fichiers Markdown ordinaires dans un dossier, une application Rust native, la transcription hors ligne et des agents durables nommés Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-anytype.webp',
			alt: 'Visuel comparatif Noura et Anytype présentant les icônes des deux applications côte à côte',
			caption:
				'Anytype organise des espaces chiffrés autour d’objets Protobuf, de types et de relations. Noura range notes, tâches, projets, calendrier, transcriptions et mémoire d’agents en fichiers Markdown dans un seul dossier.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'anytype-strengths-and-tradeoffs',
				heading:
					'Les atouts d’Anytype, et les limites du stockage Protobuf',
				paragraphs: [
					'Anytype prend la confidentialité et le travail hors ligne au sérieux depuis ses débuts. Son protocole any-sync, audité par Cure53, chiffre les espaces de bout en bout, gère la synchronisation pair-à-pair sur réseau local et peut être auto-hébergé. L’application de base n’impose aucun mur payant sur les fonctions, tourne sur macOS, Windows, Linux, iOS et Android, intègre des discussions directes et par espace (Multi-Chats) et fournit un serveur MCP officiel (@anyproto/anytype-mcp) pour connecter des clients IA locaux.',
					'Le principal compromis se cache sous l’interface. Anytype enregistre vos données sous forme de fichiers binaires Protobuf et de journaux CRDT dans une base interne. Impossible de pointer Git, VS Code, Neovim, grep ou un script directement sur vos notes pour les éditer en direct. Un export en Markdown produit des copies statiques qui perdent les relations typées, les Sets et les vues dynamiques.',
					'La courbe d’apprentissage pèse aussi au quotidien. Avant d’obtenir un espace clair dans Anytype, il faut apprivoiser les Objets, Types d’objets, Relations, Sets, Collections et widgets de mise en page. Sur les gros espaces, l’interface de bureau Electron et TypeScript (anytype-ts) reliée au moteur Go (anytype-heart) peut aussi ralentir et consommer beaucoup de mémoire.',
				],
				figure: {
					src: '/blog/apps/anytype.webp',
					alt: 'Interface de bureau d’Anytype affichant la barre latérale Private Space, une galerie Plant Database et une fiche objet Golden pothos avec propriétés typées',
					caption:
						'Anytype sur ordinateur avec sa barre d’espaces, une vue Galerie en arrière-plan et la fiche d’un objet Plant structuré par propriétés.',
					width: 1878,
					height: 1048,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading: 'Des fichiers Markdown ordinaires dans un seul dossier sur disque',
				paragraphs: [
					'Noura évite tout stockage binaire propriétaire. Chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et conversation IA vit dans un fichier .md ordinaire à l’intérieur d’un dossier sur votre disque.',
					'Comme ce dossier fait foi, n’importe quel outil externe peut lire et modifier votre espace en direct. Suivez un projet dans Git, cherchez avec ripgrep, rédigez une spécification longue dans Neovim ou VS Code, ou sauvegardez le tout avec rsync. Les notes inchangées restent identiques octet pour octet à l’ouverture et à la fermeture, et des identifiants stables survivent aux déplacements et renommages dans Noura ou votre gestionnaire de fichiers.',
					'Noura s’appuie bien sur SQLite pour la recherche plein texte rapide, mais strictement en dehors du dossier de travail comme cache jetable. Supprimez chaque fichier index.sqlite sur votre disque et Noura reconstruit exactement le même état à partir de vos fichiers Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque note, tâche, fiche de projet, entrée de calendrier et transcription dans Noura correspond à un fichier Markdown ordinaire dans votre dossier.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'license-and-native-rust',
				heading: 'Licence MIT sans division et réactivité native en Rust',
				paragraphs: [
					'On présente souvent Anytype comme un logiciel entièrement libre, alors que sa licence est scindée en deux. Le protocole de synchronisation any-sync est bien sous licence MIT, tandis que les clients officiels et le moteur intermédiaire (anytype-ts et anytype-heart) relèvent de l’Any Source Available License 1.0 (ASAL 1.0). Cette licence source-available restreint l’usage commercial et la redistribution et n’est pas reconnue comme open source par l’OSI.',
					'Noura place son application de bureau Rust et son serveur de synchronisation chiffré officiel sous la même licence MIT, sans clauses restrictives. Particuliers, équipes et entreprises peuvent auditer, modifier, auto-héberger ou bâtir des flux commerciaux sur le code sans buter sur une licence source-available.',
					'L’application est compilée en Rust avec egui via eframe au lieu d’embarquer Chromium dans Electron. Elle s’ouvre vite, parcourt de gros dossiers sans saccades et garde une empreinte mémoire contenue même avec plusieurs vues ouvertes.',
				],
			},
			{
				id: 'plugins-tasks-and-transcription',
				heading:
					'Tâches, Projets, Calendrier et transcription hors ligne en extensions Wasm',
				paragraphs: [
					'Dans Anytype, suivre des tâches ou un calendrier demande de configurer des Types d’objets et des Sets sur mesure. L’application n’intègre ni dictée vocale, ni transcription locale de réunions, ni moteur d’extensions tierces isolées pour ajouter des vues natives.',
					'Noura repose sur un noyau Rust minimal pour les fichiers, la recherche, l’éditeur Markdown visuel et le moteur vocal local. Tout ce qui dépasse les notes fonctionne en extensions WebAssembly optionnelles et remplaçables dans Wasmtime, sur la même frontière de permissions que les extensions tierces écrites en Rust ou en TypeScript. Activez chaque module dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Tâches réunit les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Toutes (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets structure les chantiers suivis en vues Tableau (Board), Liste (List) et Fichiers (Files) sur le même dossier Markdown.',
					'Calendrier affiche des grilles mois, semaine et jour avec vos tâches datées sans bricoler de filtres de Sets.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système hors ligne sur votre ordinateur et écrivent un texte Markdown propre dans votre dossier, sans envoi audio vers un nuage.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Extension native Tâches de Noura affichant les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes dans l’application Rust',
					caption:
						'Noura Tâches fonctionne comme une extension WebAssembly intégrée avec une interface native adossée à des fichiers Markdown ordinaires.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-anytype-mcp',
				heading: 'Des Orbs sur fichiers clairs face à @anyproto/anytype-mcp',
				paragraphs: [
					'Anytype fournit un serveur MCP officiel (@anyproto/anytype-mcp) qui relie des clients comme Claude Desktop ou Cursor à votre application locale via son API. C’est utile pour interroger vos objets dans une discussion interactive sans exposer votre base sur un serveur tiers. Les agents externes restent toutefois dépendants de l’application Anytype ouverte comme passerelle, et Anytype n’embarque pas d’agents autonomes.',
					'Noura ouvre deux voies aux outils externes : brancher Claude, Cursor ou un autre client sur noura mcp en local via les mêmes services Rust que l’application, ou laisser un agent de code lire et modifier directement les fichiers Markdown du dossier même quand Noura est fermé.',
					'En plus de MCP, Noura intègre les Orbs : des agents durables décrits en Markdown qui gardent leur mémoire persistante en Markdown dans votre dossier. Un Orb s’exécute à la demande, selon un horaire ou dès qu’un événement survient dans le dossier (par exemple résumer une réunion et préparer les tâches dès la fin d’une transcription).',
					'Le contrôle d’accès appartient au noyau Rust plutôt qu’à la discipline d’un prompt. Des autorisations signées par appareil (Grants) limitent les dossiers, les outils et les hôtes réseau accessibles à chaque Orb. Dès qu’une exécution lit une entrée non fiable provenant du web, d’une édition partagée ou d’un outil, Noura applique la règle de deux (Rule of Two) et suspend tout appel réseau sortant avant qu’un contenu local ne quitte votre poste. Les Orbs fonctionnent avec vos clés API (BYOK), une connexion ChatGPT ou des modèles locaux Ollama.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface IA et Orbs de Noura travaillant directement sur les fichiers Markdown locaux sous contrôle de permissions explicites',
					caption:
						'Les Orbs de Noura exécutent des routines planifiées ou déclenchées sur votre dossier Markdown, avec mémoire en fichiers clairs, Grants signés et règle de deux.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'sync-pricing-and-platforms',
				heading: 'Tarifs 2026, synchronisation chiffrée et plateformes',
				paragraphs: [
					'Les deux applications sont gratuites hors ligne sur ordinateur et facturent principalement l’espace de synchronisation chiffrée hébergée. Le forfait Gratuit d’Anytype offre 100 Mo de sauvegarde distante et 10 canaux partagés. Les paliers payants couvrent Plus (environ 4 $/mois annuel ou 5 $/mois mensuel pour 1 Go), Pro (environ 8 $/mois annuel ou 10 $/mois mensuel pour 10 Go), Ultra (environ 16 $/mois annuel ou 20 $/mois mensuel pour 100 Go) et Business (environ 20 €/éditeur/mois). Auto-héberger un nœud any-sync supprime les frais de stockage hébergé.',
					'La synchronisation hébergée chiffrée de bout en bout de Noura suit des tarifs proches sur les premiers paliers : Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres). Le serveur officiel sous licence MIT s’auto-héberge aussi gratuitement sur SQLite ou PostgreSQL.',
					'La couverture mobile reste le principal écart aujourd’hui. Anytype propose déjà des applications iOS et Android abouties en plus de macOS, Windows et Linux, ainsi que la synchronisation pair-à-pair sur réseau local et les Multi-Chats. Noura fonctionne nativement sur macOS, Windows et Linux dès maintenant, tandis que les applications iOS et Android suivent sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs Anytype',
				paragraphs: [
					'Les deux outils chiffrent la synchronisation de bout en bout et fonctionnent hors ligne sans compte. Ils se distinguent sur le format de stockage, la licence, le moteur de bureau, la transcription vocale et les agents autonomes.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Anytype'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT intégrale (application de bureau et serveur de synchro)',
							'Scindée : protocole any-sync en MIT ; clients et moteur (anytype-ts, anytype-heart) source-available (ASAL 1.0)',
						],
						[
							'Format de stockage',
							'Fichiers Markdown (.md) dans un dossier ; cache SQLite externe jetable',
							'Base locale binaire Protobuf + CRDT ; l’export Markdown perd relations et vues dynamiques',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe dans VS Code, Neovim, Git et en CLI ; notes inchangées identiques octet pour octet',
							'Pas d’édition directe en .md sur disque ; export manuel requis pour le texte brut',
						],
						[
							'Moteur de bureau',
							'Binaire natif Rust + egui (eframe)',
							'Interface Electron / TypeScript (anytype-ts) + moteur Go (anytype-heart)',
						],
						[
							'Chiffrement et synchro',
							'Synchro E2EE zéro-connaissance hébergée ou serveur MIT auto-hébergé (SQLite/PostgreSQL)',
							'Protocole any-sync E2EE audité par Cure53, synchro P2P/réseau local et nœuds auto-hébergeables',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité ; E2EE hébergée 0 $ Gratuit (100 Mo), 4 $/mois an Standard (1 Go), 8 $/mois an Plus (10 Go) ; 0 $ auto-hébergé MIT',
							'Gratuit 0 $ (100 Mo, 10 canaux partagés) ; Plus ~4 $/mois an (1 Go) ; Pro ~8 $/mois an (10 Go) ; Ultra ~16 $/mois an (100 Go) ; Business ~20 €/éditeur/mois',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm intégrées : Tâches, Projets (Tableau, Liste, Fichiers) et Calendrier activables par dossier',
							'À monter via Types d’objets, Relations, Sets et Collections ; Multi-Chats directs et par espace intégrés',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées vers Markdown',
							'Aucune fonction intégrée',
						],
						[
							'Extensibilité',
							'Extensions WebAssembly isolées (SDK Rust ou TypeScript) sur une même frontière',
							'Pas de moteur d’extensions tierces ; API locale pour intégrations externes',
						],
						[
							'IA, MCP et agents',
							'noura mcp local + accès direct au dossier + Orbs intégrés (mémoire Markdown, horaires/événements, Grants, règle de deux ; BYOK, ChatGPT, Ollama)',
							'Serveur MCP local officiel @anyproto/anytype-mcp pour clients IA externes ; pas d’agents autonomes intégrés',
						],
						[
							'Plateformes',
							'macOS, Windows et Linux natifs (iOS et Android sur la feuille de route)',
							'macOS, Windows, Linux, iOS et Android',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon de travailler',
				paragraphs: [
					'Gardez Anytype si vous avez besoin d’applications iOS et Android dès aujourd’hui, d’une synchronisation pair-à-pair sur réseau local, de bases d’objets typés avec Sets et galeries, de discussions Multi-Chats intégrées ou d’un forfait hébergé de 100 Go.',
					'Choisissez Noura si vous voulez des fichiers Markdown ordinaires sur disque compatibles avec Git et vos éditeurs habituels, une licence MIT complète sur le client comme sur le serveur, une application Rust native sans lourdeur Electron, la dictée et la transcription de réunions hors ligne, des extensions WebAssembly isolées et des agents Orbs encadrés par des Grants signés et la règle de deux.',
					'Pour essayer Noura sur vos notes actuelles, exportez un espace Anytype en Markdown, ouvrez ce dossier directement dans Noura sur macOS, Windows ou Linux, puis activez uniquement les extensions utiles dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'Anytype stocke vos espaces locaux en binaire Protobuf + CRDT et sépare sa licence entre MIT (any-sync) et source-available ASAL 1.0 (anytype-ts, anytype-heart) ; Noura est sous licence MIT du client au serveur et garde tout en fichiers .md ordinaires.',
			'Anytype convient mieux si vous cherchez des applications mobiles prêtes aujourd’hui, la synchro P2P locale, des bases d’objets typés et des Multi-Chats, tandis que Noura apporte la vitesse native Rust, une prise en main directe, des extensions WebAssembly et la transcription hors ligne.',
			'Les deux outils prennent en charge MCP (@anyproto/anytype-mcp contre noura mcp local), et Noura ajoute l’accès direct aux fichiers ainsi que des Orbs durables à mémoire Markdown, Grants signés et règle de deux.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Obsidian',
				href: '/fr/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs Logseq',
				href: '/fr/blog/noura-vs-logseq/',
			},
			{
				label: 'Auto-héberger sa synchronisation Markdown chiffrée',
				href: '/fr/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Encadrer les agents IA avec la règle de deux',
				href: '/fr/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: 'Anytype est-il entièrement open source comme Noura ?',
				answer:
					'Non. Anytype utilise une licence scindée : le protocole any-sync est sous licence MIT, mais les clients officiels et le moteur intermédiaire (anytype-ts et anytype-heart) utilisent la licence source-available ASAL 1.0, qui restreint l’usage commercial et la redistribution et n’est pas reconnue par l’OSI. Noura publie son application Rust et son serveur de synchronisation sous licence MIT.',
			},
			{
				question: 'Anytype enregistre-t-il de vrais fichiers Markdown sur disque ?',
				answer:
					'Non. Anytype conserve chaque espace dans un stockage local binaire Protobuf et CRDT. Vous pouvez exporter vos pages en Markdown, mais l’export perd les relations typées, les Sets et les vues dynamiques. Noura enregistre directement notes, tâches, projets, calendrier, transcriptions et mémoire IA en fichiers .md dans un dossier.',
			},
			{
				question:
					'Anytype prend-il en charge MCP, et qu’apporte Noura de différent pour l’IA ?',
				answer:
					'Oui. Anytype publie un serveur MCP officiel (@anyproto/anytype-mcp) qui permet à Claude Desktop ou Cursor de lire vos objets via son API locale. Noura offre noura mcp en local et l’accès direct aux fichiers sur disque, plus des Orbs intégrés qui tournent sur horaires ou événements avec mémoire Markdown persistante, Grants et règle de deux, compatibles BYOK, ChatGPT et Ollama.',
			},
			{
				question:
					'Comment Anytype et Noura se comparent-ils sur le chiffrement et l’auto-hébergement ?',
				answer:
					'Les deux chiffrent les données synchronisées de bout en bout avant l’envoi et permettent d’auto-héberger la synchronisation gratuitement. Anytype s’appuie sur son protocole MIT any-sync audité par Cure53 avec synchro pair-à-pair locale. Noura fournit un serveur zéro-connaissance sous licence MIT sur SQLite ou PostgreSQL, en plus de forfaits hébergés dès 0 $ pour 100 Mo.',
			},
			{
				question: 'Puis-je transférer mes notes d’Anytype vers Noura ?',
				answer:
					'Oui. Exportez votre espace Anytype en Markdown, décompressez le dossier sur votre disque et ouvrez-le directement dans Noura. Le texte, les titres et les liens suivent sous forme de fichiers .md ordinaires ; les Sets, Relations et galeries propres à Anytype sont convertis en Markdown standard lors de l’export.',
			},
		],
	},
	es: {
		slug: 'noura-vs-anytype',
		title:
			'Noura vs. Anytype: archivos Markdown planos, código abierto MIT y Orbs fuera de Protobuf',
		metaTitle: 'Noura vs. Anytype: Markdown plano, MIT y Orbs | Noura',
		description:
			'Compara Noura y Anytype: Markdown plano frente a Protobuf y CRDT, licencia MIT frente a ASAL 1.0, sincronización E2EE, MCP, transcripción sin conexión, precios 2026 y Orbs.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Anytype construyó uno de los espacios de trabajo locales por objetos con cifrado de extremo a extremo más sólidos del mercado, con sincronización punto a punto y un servidor MCP oficial. Noura comparte esa apuesta por la privacidad local y el cifrado, pero toma un camino más directo y completamente bajo licencia MIT: archivos Markdown comunes en una carpeta del disco, velocidad nativa en Rust, transcripción sin conexión integrada y agentes persistentes Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-anytype.webp',
			alt: 'Gráfico comparativo de Noura y Anytype con los íconos de ambas aplicaciones lado a lado',
			caption:
				'Anytype organiza espacios locales cifrados alrededor de objetos Protobuf, tipos y relaciones. Noura guarda notas, tareas, proyectos, calendario, transcripciones y memoria de agentes como archivos Markdown en una sola carpeta.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'anytype-strengths-and-tradeoffs',
				heading:
					'Lo que Anytype hace bien y dónde el almacenamiento Protobuf genera fricción',
				paragraphs: [
					'Anytype merece reconocimiento por tomarse en serio la privacidad y el trabajo sin conexión desde el inicio. Su motor any-sync, auditado por Cure53, cifra los espacios de extremo a extremo, soporta sincronización punto a punto en red local y se puede autoalojar. La app principal no bloquea funciones tras muros de pago, funciona en macOS, Windows, Linux, iOS y Android, incluye chats directos y de espacio (Multi-Chats) para colaborar y ofrece un servidor MCP oficial (@anyproto/anytype-mcp) para que herramientas de IA consulten tu instancia local.',
					'El principal compromiso está bajo la superficie. Anytype almacena tu espacio como registros binarios Protobuf y registros CRDT dentro de un almacén interno. No puedes apuntar Git, VS Code, Neovim, grep ni un script a tus notas en disco para editarlas en vivo. Exportar a Markdown produce copias estáticas que pierden las relaciones tipadas, los Sets y las vistas dinámicas de Anytype.',
					'Modelar el trabajo diario en Anytype también implica una curva de aprendizaje mayor que escribir en carpetas. Antes de que el espacio se sienta ordenado tienes que dominar Objetos, Tipos de objeto, Relaciones, Sets, Colecciones y widgets de diseño. En espacios grandes, su interfaz de escritorio en Electron y TypeScript (anytype-ts) conectada al middleware en Go (anytype-heart) puede sentirse bastante más pesada que una app nativa.',
				],
				figure: {
					src: '/blog/apps/anytype.webp',
					alt: 'Interfaz de escritorio de Anytype mostrando la barra lateral Private Space, una galería Plant Database y un objeto Golden pothos con propiedades tipadas',
					caption:
						'Anytype en escritorio con su barra lateral de espacios, un Set de galería en segundo plano y la ficha de un objeto Plant con propiedades estructuradas.',
					width: 1878,
					height: 1048,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading: 'Archivos Markdown comunes en una sola carpeta del disco',
				paragraphs: [
					'Noura evita por completo los almacenes binarios de objetos. Cada nota, tarea, ficha de proyecto, entrada de calendario, transcripción de reunión y conversación de IA vive como un archivo .md común dentro de una sola carpeta en tu unidad.',
					'Como esa carpeta es la fuente de verdad, cualquier herramienta externa puede leer o editar tu espacio en vivo al instante. Haz commit de un proyecto en Git, busca entre carpetas con ripgrep, edita una especificación larga en Neovim o VS Code, o respalda el directorio con rsync. Las notas sin cambios quedan idénticas byte por byte al abrirse y cerrarse, y los identificadores estables sobreviven a movimientos y cambios de nombre en Noura o en tu gestor de archivos.',
					'Noura mantiene una base SQLite local para búsquedas rápidas de texto completo, estrictamente fuera de la carpeta de trabajo como caché desechable. Borra cada archivo index.sqlite del disco y Noura reconstruye el mismo estado exacto desde tus archivos Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando carpetas Markdown junto a una nota abierta en el editor nativo en Rust',
					caption:
						'Cada nota, tarea, ficha de proyecto, entrada de calendario y transcripción en Noura vive como un archivo Markdown común en una carpeta bajo tu control.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'license-and-native-rust',
				heading: 'Código abierto MIT sin divisiones y velocidad nativa en Rust',
				paragraphs: [
					'Suele describirse a Anytype como código abierto, aunque en realidad su licencia está dividida. El protocolo any-sync se publica bajo licencia MIT, pero los clientes oficiales y el middleware (anytype-ts y anytype-heart) usan la licencia Any Source Available License 1.0 (ASAL 1.0). ASAL 1.0 restringe el uso comercial y la redistribución, por lo que las apps oficiales son de código disponible (source-available) y no código abierto aprobado por la OSI.',
					'Noura publica tanto su aplicación de escritorio nativa en Rust como su servidor oficial de sincronización cifrada bajo licencia MIT, sin términos divididos. Personas, equipos y empresas pueden auditar, bifurcar, autoalojar o construir flujos comerciales sobre el código sin chocar con restricciones source-available.',
					'El cliente de escritorio está compilado en Rust con egui sobre eframe en lugar de empaquetar Chromium en Electron. El arranque en frío es rápido, desplazarse por carpetas grandes responde sin tirones y el consumo de memoria se mantiene bajo incluso con varias vistas abiertas.',
				],
			},
			{
				id: 'plugins-tasks-and-transcription',
				heading:
					'Tareas, Proyectos, Calendario y transcripción sin conexión como plugins Wasm',
				paragraphs: [
					'Anytype permite armar gestores de tareas o agendas a partir de Tipos de objeto y Sets personalizados, pero no incluye dictado por voz sin conexión ni transcripción de reuniones, ni un entorno de plugins aislados de terceros para añadir vistas nativas.',
					'Noura mantiene un núcleo compacto en Rust para archivos, búsqueda, el editor Markdown visual y el motor de voz local. Cada flujo más allá de las notas corre como un plugin WebAssembly opcional y reemplazable en Wasmtime, bajo el mismo límite de permisos expuesto a plugins de terceros en Rust y TypeScript. Activa lo que necesite cada carpeta en Ajustes > Complementos:',
				],
				bullets: [
					'Tareas ofrece vistas de Hoy, Próximos 7 días, Todas y Mis listas con vencimientos, prioridades y enlaces directos a tus notas.',
					'Proyectos organiza el trabajo en varios pasos con vistas de Tablero, Lista y Archivos sobre la misma carpeta Markdown.',
					'Calendario muestra cuadrículas de mes, semana y día junto a tus tareas con fecha sin armar filtros de Sets a mano.',
					'Dictado y Transcripción de reuniones capturan el micrófono o el audio del sistema sin conexión en tu equipo y guardan transcripciones limpias en Markdown directo en tu carpeta, sin subir audio a la nube.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Plugin nativo de Tareas de Noura mostrando las vistas Hoy, Próximos 7 días, Todas y Mis listas dentro de la app de escritorio en Rust',
					caption:
						'Noura Tareas corre como un plugin WebAssembly oficial con vistas de escritorio nativas guardadas como archivos Markdown comunes.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-anytype-mcp',
				heading: 'Agentes Orbs en archivos planos frente a @anyproto/anytype-mcp',
				paragraphs: [
					'Anytype incluye un servidor MCP oficial (@anyproto/anytype-mcp) que conecta clientes como Claude Desktop o Cursor con tu app local mediante su API. Es una buena opción para que una sesión interactiva consulte espacios o lea objetos sin subir tu bóveda a un servidor externo. Aun así, los agentes externos dependen de que la app de Anytype esté abierta como puente, y Anytype no trae agentes autónomos integrados.',
					'Noura trabaja con herramientas externas de dos formas: conecta Claude, Cursor u otro cliente mediante noura mcp en local sobre los mismos servicios en Rust que usa la app, o deja que los agentes lean y editen directamente la carpeta Markdown en disco incluso cuando Noura está cerrado.',
					'Además, Noura incluye Orbs: agentes persistentes definidos en archivos Markdown comunes que guardan su memoria persistente en Markdown dentro de tu carpeta de trabajo. Un Orb puede ejecutarse bajo demanda, según un horario recurrente o cuando ocurre un evento en la carpeta (por ejemplo, resumir una transcripción de reunión y proponer tareas de seguimiento en cuanto termina la grabación).',
					'El control de permisos reside en el entorno de ejecución en Rust en vez de confiar en el prompt. Los Grants firmados por dispositivo limitan qué carpetas, herramientas y servidores de red puede tocar cada Orb. Cuando una ejecución lee datos externos no confiables desde la web, una edición compartida o una herramienta, Noura aplica la Regla de dos (Rule of Two) y pausa las llamadas de red salientes antes de que texto local salga del equipo. Los Orbs funcionan con claves API propias (BYOK), inicio de sesión de ChatGPT o modelos locales de Ollama.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat de IA y Orbs de Noura trabajando directamente sobre archivos Markdown locales bajo permisos explícitos',
					caption:
						'Los Orbs de Noura ejecutan rutinas programadas y por eventos directo en tu carpeta Markdown, con memoria en archivos planos bajo Grants firmados y protección de la Regla de dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'sync-pricing-and-platforms',
				heading: 'Precios 2026, sincronización cifrada y cobertura de plataformas',
				paragraphs: [
					'Ambos productos te dejan usar la app de escritorio sin conexión por $0 y cobran principalmente por el espacio de sincronización cifrada alojada. El plan Free de Anytype incluye 100 MB de respaldo remoto y hasta 10 canales compartidos. Los planes de pago escalan con Plus (unos $4/mes facturado anual o $5/mes mensual por 1 GB), Pro (unos $8/mes anual o $10/mes mensual por 10 GB), Ultra (unos $16/mes anual o $20/mes mensual por 100 GB) y Business (alrededor de 20 €/editor/mes). Autoalojar un nodo any-sync elimina los costos de almacenamiento en la nube.',
					'La sincronización cifrada alojada de Noura se alinea de cerca en los primeros niveles: Free ($0, 100 MB, 1 espacio de trabajo, hasta 4 miembros), Standard ($4/mes facturado anual o $5/mes mensual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual o $10/mes mensual, 10 GB, 10 espacios, hasta 20 miembros). También puedes autoalojar el servidor MIT de Noura en SQLite o PostgreSQL por $0.',
					'El soporte de plataformas es la diferencia principal a ponderar hoy. Anytype ya ofrece apps maduras para iOS y Android junto a macOS, Windows y Linux, además de sincronización P2P en red local y Multi-Chats integrados. Noura corre hoy de forma nativa en macOS, Windows y Linux, con las apps de iOS y Android en la hoja de ruta.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa lado a lado: Noura vs. Anytype',
				paragraphs: [
					'Ambas aplicaciones cifran la sincronización de extremo a extremo y funcionan sin conexión ni cuenta. Se diferencian en el formato de archivos, la licencia, el motor de escritorio, la transcripción de voz y los agentes autónomos.',
				],
				table: {
					headers: ['Criterio', 'Noura', 'Anytype'],
					rows: [
						[
							'Licencia y código',
							'Código abierto MIT sin divisiones (app de escritorio y servidor de sincronización)',
							'Dividida: protocolo any-sync es MIT; clientes oficiales y middleware (anytype-ts, anytype-heart) son source-available (ASAL 1.0)',
						],
						[
							'Formato de almacenamiento',
							'Archivos Markdown (.md) en una carpeta; caché SQLite externa desechable',
							'Almacén local binario Protobuf + CRDT; exportar a Markdown pierde relaciones y vistas dinámicas',
						],
						[
							'Editores externos y Git',
							'Edición en vivo en VS Code, Neovim, Git y herramientas CLI; notas sin cambios idénticas byte por byte',
							'Sin edición en vivo de carpetas .md en disco; requiere exportación manual a texto plano',
						],
						[
							'Motor de escritorio',
							'Binario nativo en Rust + egui (eframe)',
							'Interfaz Electron / TypeScript (anytype-ts) + middleware en Go (anytype-heart)',
						],
						[
							'Cifrado y sincronización',
							'Sincronización E2EE de conocimiento cero alojada o servidor MIT autoalojado (SQLite/PostgreSQL)',
							'any-sync E2EE auditado por Cure53, sincronización P2P en red local y nodos autoalojables',
						],
						[
							'Precios en 2026',
							'Escritorio gratuito ilimitado; E2EE alojado $0 Free (100 MB), $4/mes anual Standard (1 GB), $8/mes anual Plus (10 GB); $0 autoalojado MIT',
							'Free $0 (100 MB respaldo, 10 canales compartidos); Plus ~$4/mes anual (1 GB); Pro ~$8/mes anual (10 GB); Ultra ~$16/mes anual (100 GB); Business ~20 €/editor/mes',
						],
						[
							'Tareas, Proyectos y Calendario',
							'Plugins Wasm integrados: Tareas, Proyectos (Tablero, Lista, Archivos) y Calendario listos por carpeta',
							'Configurables mediante Tipos de objeto, Relaciones, Sets y Colecciones; Multi-Chats directos y por espacio incluidos',
						],
						[
							'Voz y transcripción',
							'Dictado y Transcripción de reuniones sin conexión directo a Markdown',
							'Sin función integrada',
						],
						[
							'Extensibilidad',
							'Plugins WebAssembly aislados (SDK en Rust o TypeScript) bajo un mismo límite de permisos',
							'Sin motor de plugins de terceros; API local para integraciones externas',
						],
						[
							'IA, MCP y agentes',
							'noura mcp local + acceso directo a carpeta + Orbs integrados (memoria Markdown, horarios/eventos, Grants, Regla de dos; BYOK, ChatGPT, Ollama)',
							'Servidor MCP local oficial @anyproto/anytype-mcp para clientes de IA externos; sin agentes autónomos integrados',
						],
						[
							'Plataformas',
							'macOS, Windows y Linux nativos (iOS y Android en la hoja de ruta)',
							'macOS, Windows, Linux, iOS y Android',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Qué espacio de trabajo encaja contigo',
				paragraphs: [
					'Quédate con Anytype si necesitas apps para iOS y Android hoy, sincronización punto a punto en red local, bases de objetos tipados con Sets y galerías, Multi-Chats directos o de espacio, o planes alojados de 100 GB.',
					'Elige Noura si quieres archivos Markdown comunes en disco compatibles con Git y editores externos, una licencia MIT completa para la app de escritorio y el servidor, velocidad nativa en Rust sin la carga de Electron, dictado y transcripción de reuniones sin conexión integrados, plugins WebAssembly aislados y agentes persistentes Orbs regulados por Grants firmados y la Regla de dos.',
					'Para probar Noura con tus notas actuales, exporta un espacio desde Anytype como Markdown, abre esa carpeta directamente en Noura en macOS, Windows o Linux y activa solo los plugins que necesites en Ajustes > Complementos.',
				],
			},
		],
		takeaways: [
			'Anytype guarda espacios locales cifrados en binario Protobuf + CRDT y divide su licencia entre MIT (any-sync) y source-available ASAL 1.0 (anytype-ts, anytype-heart); Noura es MIT en cliente y servidor y guarda todo como archivos .md comunes en disco.',
			'Anytype destaca si necesitas apps móviles hoy, sincronización P2P local, bases de objetos tipados y Multi-Chats, mientras Noura aporta velocidad nativa en Rust, menos complejidad conceptual, plugins WebAssembly aislados y dictado y transcripción sin conexión.',
			'Ambos soportan MCP (@anyproto/anytype-mcp frente a noura mcp local), y Noura suma acceso directo a archivos planos y agentes persistentes Orbs con memoria Markdown, Grants firmados y controles de la Regla de dos.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Obsidian',
				href: '/es/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Logseq',
				href: '/es/blog/noura-vs-logseq/',
			},
			{
				label: 'Autoaloja sincronización Markdown cifrada de extremo a extremo',
				href: '/es/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Aislar agentes de IA con la Regla de dos',
				href: '/es/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: '¿Anytype es completamente de código abierto como Noura?',
				answer:
					'No. Anytype tiene licencia dividida: el protocolo any-sync es MIT, mientras que sus clientes oficiales y middleware (anytype-ts y anytype-heart) usan la licencia source-available ASAL 1.0, que restringe el uso comercial y la redistribución y no es código abierto aprobado por la OSI. Noura licencia bajo MIT tanto su app de escritorio en Rust como su servidor de sincronización oficial.',
			},
			{
				question: '¿Anytype guarda archivos Markdown planos en el disco?',
				answer:
					'No. Anytype guarda tu espacio en disco como registros binarios Protobuf y CRDT. Puedes exportar a Markdown, aunque al exportar se pierden las relaciones tipadas, los Sets y las vistas dinámicas. Noura guarda notas, tareas, proyectos, calendario, transcripciones y memoria de IA directamente como archivos .md en una sola carpeta.',
			},
			{
				question:
					'¿Anytype soporta MCP y cómo se compara con Noura en flujos de IA?',
				answer:
					'Sí. Anytype ofrece un servidor MCP oficial (@anyproto/anytype-mcp) para que clientes como Claude Desktop o Cursor busquen y lean objetos mediante la API local de Anytype. Noura ofrece noura mcp local más acceso directo a los archivos en disco, y añade Orbs integrados que corren por horario o eventos con memoria Markdown persistente, Grants y controles de la Regla de dos con BYOK, ChatGPT o Ollama.',
			},
			{
				question: '¿Cómo se comparan Anytype y Noura en cifrado y autoalojamiento?',
				answer:
					'Ambos cifran los datos sincronizados de extremo a extremo antes de subirlos y permiten autoalojamiento sin costo de licencia. Anytype usa su protocolo MIT any-sync auditado por Cure53 con sincronización P2P y en red local. Noura ofrece un servidor de conocimiento cero bajo licencia MIT para SQLite o PostgreSQL, además de planes alojados desde $0 por 100 MB.',
			},
			{
				question: '¿Puedo mover mis notas de Anytype a Noura?',
				answer:
					'Sí. Exporta tu espacio de Anytype a Markdown, descomprime los archivos en una carpeta de tu disco y ábrela directamente en Noura. El texto, los encabezados y los enlaces pasan como archivos .md comunes; los Sets, Relaciones y galerías propios de Anytype se aplanan a Markdown estándar al exportar.',
			},
		],
	},
};
