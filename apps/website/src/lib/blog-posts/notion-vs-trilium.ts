import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'notion-vs-trilium',
		title:
			'Notion vs. Trilium Notes: Cloud Collaboration vs. Self-Hosted Control',
		metaTitle: 'Notion vs. Trilium Notes (TriliumNext) in 2026 | Noura',
		description:
			'Compare Notion and Trilium Notes (TriliumNext) on cloud databases vs. self-hosted SQLite, tasks, privacy, pricing, and how Noura bridges both.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Notion and Trilium Notes sit at opposite ends of workspace design. Notion gives teams polished block pages, relational databases, Kanban boards, and real-time multiplayer editing inside a proprietary cloud. TriliumNext (the active AGPL-3.0 continuation of Trilium Notes) gives solo power users a free self-hosted Docker sync server, a web UI, and an infinite scriptable note tree inside a local SQLite database.',
		heroVisual: {
			src: '/blog/notion-vs-trilium.webp',
			alt: 'Visual comparison of Notion cloud workspace blocks and Trilium Notes self-hosted knowledge tree',
			caption:
				'Notion trades data custody and per-seat fees for zero-ops collaboration; TriliumNext trades team features and modern polish for self-hosted control.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'cloud-vs-self-hosted',
				heading: 'Two opposite bets on where your workspace lives',
				paragraphs: [
					'Comparing Notion and Trilium Notes comes down to one choice: whether you want a hosted multiplayer platform that works in any browser five seconds after signing up, or a self-hosted personal knowledge base that answers only to your own machine and server.',
					'Notion keeps everything in its own cloud infrastructure. You never patch a server, match client versions, or manage backups by hand. In return, Notion holds the encryption keys to your pages, runs cloud AI over user notes on its servers, limits offline use, and bills per seat as soon as a team grows.',
					'Trilium Notes started from the opposite assumption. In June 2025, original author @zadam handed zadam/trilium over to TriliumNext/Trilium, which is now the active official continuation under the AGPL-3.0 license. TriliumNext runs locally on your desktop and pairs with a free self-hosted Docker sync server and web interface, storing every note, attribute, and attachment inside a single SQLite file called document.db.',
				],
			},
			{
				id: 'where-notion-wins',
				heading: 'Why teams and solo users still reach for Notion',
				paragraphs: [
					'Notion earned its popularity for practical reasons. Opening a new page feels welcoming, formatting blocks requires almost no syntax knowledge, and turning a list into a relational database, Kanban board, table, or calendar view takes a few clicks.',
					'For multi-person work, Notion is in a different league from TriliumNext. Multiple teammates can edit the same specification simultaneously, leave inline comments, assign tasks, mention colleagues, and open the workspace from any browser, desktop app, iPhone, or Android phone with zero infrastructure setup.',
					'The bill and the lock-in arrive later. Notion Plus costs $10 per member per month billed yearly and only gives a limited trial of Notion AI; full Notion AI and AI Meeting Notes require Notion Business at $20 per member per month billed yearly ($2,400 per year for a 10-person team). Offline reliability remains thin compared to local desktop apps, and exporting a complex workspace produces flattened Markdown zips and CSV tables filled with UUID suffixes that break database relations.',
				],
				figure: {
					src: '/blog/apps/notion.webp',
					alt: 'Notion page showing a team stand-up note with toggle action items and a tasks-by-status bar chart',
					caption:
						'A Notion stand-up page combining nested toggle lists for action items with an embedded bar chart tracking tasks by status.',
					width: 1920,
					height: 1300,
				},
			},
			{
				id: 'where-triliumnext-wins',
				heading: 'Why privacy-minded tinkerers choose TriliumNext',
				paragraphs: [
					'TriliumNext appeals to people who refuse to pay per-seat cloud rent or keep private notes on a third-party server where the vendor holds the keys. Running the official Docker container gives you multi-device sync and browser access at zero software cost under AGPL-3.0.',
					'Its note tree can do things Notion pages cannot. Cloning lets a single note appear under multiple parent branches without duplicating content, so edits show up everywhere at once. Hoisting turns any subtree into a focused workspace root. You also get CKEditor 5 for rich WYSIWYG editing, built-in #calendarRoot Day Notes, promoted attributes, typed relations, an HTTP API (ETAPI), and inline JavaScript scripting right inside notes.',
					'Those strengths carry real daily trade-offs that show up across Reddit, Hacker News, and GitHub threads:',
				],
				bullets: [
					'Single-user SQLite lock-in: all notes sit inside one document.db file instead of plain .md files you can grep, open in VS Code, or track in Git diffs, and there is no real-time multi-user collaboration.',
					'No native task manager: unlike Notion’s built-in task databases and boards, TriliumNext has no first-party task system. Tracking tasks requires community showcase templates, promoted attributes like todoDate, and custom JavaScript scripts.',
					'Version-locked sync and fragile scripts: desktop clients and the self-hosted server must stay on matching versions to sync, and rapid TriliumNext refactors have broken older personal scripts.',
					'Dated interface and mobile gap: the utilitarian CKEditor/Electron UI feels older than modern tools, the Capacitor Android app lacks background sync, and there is still no official native iOS app (only web/PWA or third-party clients).',
				],
				figure: {
					src: '/blog/apps/trilium.webp',
					alt: 'TriliumNext desktop interface with the hierarchical note tree, rich-text editor, table of contents, and mobile view',
					caption:
						'TriliumNext desktop interface with the collapsible note tree, rich-text editor, right-hand table of contents, and companion mobile web layout.',
					width: 1920,
					height: 1315,
				},
			},
			{
				id: 'side-by-side-comparison',
				heading: 'Side-by-side: Notion vs. Trilium Notes (TriliumNext)',
				paragraphs: [
					'Notion and TriliumNext rarely overlap in who they serve best: one optimizes for managed team collaboration, the other for self-hosted solo knowledge management.',
				],
				table: {
					headers: ['Dimension', 'Notion', 'Trilium Notes (TriliumNext)'],
					rows: [
						[
							'Hosting & custody',
							'Proprietary cloud hosted by Notion; vendor holds keys',
							'Local desktop + free self-hosted Docker sync server (AGPL-3.0, maintained under TriliumNext/Trilium since June 2025)',
						],
						[
							'Storage & export',
							'Closed cloud database; Markdown/CSV export flattens relations and adds UUID suffixes',
							'Single local SQLite database (document.db); not plain .md files on disk without export',
						],
						[
							'Tasks, Kanban & databases',
							'Built-in relational databases, Kanban boards, task views, and linked calendars',
							'Built-in #calendarRoot Day Notes only; no native task manager (requires showcase templates, todoDate, and JS scripts)',
						],
						[
							'Collaboration',
							'Real-time multiplayer editing, comments, permissions, and guest sharing',
							'Single-user design; no real-time team editing',
						],
						[
							'Offline reliability',
							'Cloud-first web wrapper; limited offline access',
							'Full local offline desktop access; syncs when server is reachable on a matching version',
						],
						[
							'Interface & feel',
							'Polished block UI with quick onboarding for non-technical teams',
							'Utilitarian, denser CKEditor 5 / Electron interface aimed at power users',
						],
						[
							'Mobile & web access',
							'Web app plus polished native iOS and Android apps',
							'Built-in self-hosted web UI; Capacitor Android app without background sync; no official native iOS app',
						],
						[
							'Extensibility',
							'Public REST API, webhooks, and embeds inside a closed feature set',
							'Promoted attributes, relations, ETAPI, and inline JS scripts (subject to breakage across rapid refactors)',
						],
						[
							'Privacy & encryption',
							'Encrypted in transit and at rest by vendor (not end-to-end encrypted)',
							'Data stays on your hardware; optional protected notes inside Trilium',
						],
						[
							'Pricing',
							'Free personal tier; Plus $10/member/mo yearly; Business $20/member/mo yearly for full Notion AI and AI Meeting Notes',
							'Free and open source (you pay only for your own VPS or homelab hardware)',
						],
						[
							'AI & agents',
							'Cloud Notion AI running over workspace data on vendor servers',
							'No built-in AI or agent runtime; DIY ETAPI scripts only',
						],
					],
				},
			},
			{
				id: 'the-gap-between-them',
				heading: 'The trade-off neither tool avoids',
				paragraphs: [
					'Looking closely at both options explains why people bounce back and forth between them. Notion gives you calm daily views for notes, tasks, projects, and schedules, then puts your entire knowledge base inside a closed cloud database with per-seat billing. TriliumNext gives you open-source self-hosting and zero subscription fees, then asks you to live inside a single SQLite file, tolerate a dated utilitarian UI, and maintain JavaScript scripts just to keep a to-do list.',
					'Neither tool lets you keep plain Markdown files in a normal folder while still giving you a calm native desktop workspace for everyday tasks, projects, calendar, and AI.',
				],
				diagram: {
					src: '/blog/diagrams/notion-vs-trilium-gap-en.webp',
					alt: 'Three-column comparison of trade-offs across Notion, TriliumNext, and Noura',
					caption: 'Notion trades ownership for convenience, TriliumNext trades ergonomics and file portability for self-hosting, and Noura keeps plain files with built-in workflows.',
					width: 1840,
					height: 820,
				},
			},
			{
				id: 'noura-calm-local-files',
				heading:
					'Noura: Notion-grade calm on plain local files with MIT self-hosted sync',
				paragraphs: [
					'If you like Notion’s daily clarity and TriliumNext’s independence from proprietary clouds, Noura was built to sit directly in that middle ground.',
					'Every note, task, project brief, calendar entry, meeting transcript, and AI chat in Noura is stored as a plain Markdown or ordinary file inside one folder on your disk. SQLite (index.sqlite) acts strictly as a local, disposable search cache: delete it and Noura rebuilds the exact same state from your files. You can copy your workspace to a drive, inspect it in VS Code, grep it from a terminal, or commit it to Git without running an export.',
					'The desktop client is MIT open source and written natively in Rust with egui for macOS, Windows, and Linux. Startup is fast, memory use stays low, and the interface feels calm and uncluttered compared to Trilium’s utilitarian CKEditor/Electron shell. When you want multi-device or team sync, every byte is end-to-end encrypted on your device before upload. You can self-host the official MIT sync server on SQLite or PostgreSQL for zero license cost, or use hosted encrypted sync billed per account rather than per seat: Free (100 MB, 1 workspace, up to 4 members), Standard ($4/mo yearly or $5/mo monthly, 1 GB, up to 20 members), and Plus ($8/mo yearly or $10/mo monthly, 10 GB, up to 20 members). One honest caveat to factor in: native desktop apps ship today for macOS, Windows, and Linux, while mobile clients are still ahead on the roadmap.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop app displaying a clean native Rust interface with plain Markdown workspace folders and an open note',
					caption:
						'Noura gives you a calm native desktop UI over ordinary Markdown files, avoiding both Notion’s cloud lock-in and Trilium’s SQLite database.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-calendar-speech',
				heading:
					'Built-in Tasks, Projects, Calendar, and local meeting transcription',
				paragraphs: [
					'In Notion, you get structured workflows out of the box, and full AI Meeting Notes sit behind the $20/member/month Business plan. In TriliumNext, tasks require showcase templates, promoted attributes like todoDate, and JavaScript glue.',
					'Noura ships first-party workflows right out of the box as optional, replaceable WebAssembly plugins running on the exact same capability boundary as third-party plugins:',
				],
				bullets: [
					'Tasks with Today, Next 7 days, All, and My lists views, saved directly as plain workspace files.',
					'Projects with Board, List, and Files views so Kanban tracking and project docs live side by side.',
					'Calendar with month, week, and day grids showing your dated tasks alongside notes.',
					'Local on-device Dictation and Meeting Transcription capturing microphone and system audio straight into searchable Markdown inside your folder, free in the MIT desktop app with no audio uploaded to vendor servers.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura Calendar view displaying month and schedule grids alongside tasks and notes in a local Markdown workspace',
					caption:
						'Calendar, Tasks, Projects, and local Meeting Transcription ship as first-party WebAssembly plugins backed by ordinary files in your folder.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'long-running-agents-orbs',
				heading:
					'Integrated long-running agents (Orbs) without handing memory to a cloud VM',
				paragraphs: [
					'Notion’s AI runs on Notion’s cloud over notes Notion can decrypt. Outside Notion, 2026 has pushed AI well beyond simple chat panels toward persistent, long-running agents: DIY local daemons like OpenClaw, or cloud VM agents like Claude Duet, Grok Bot, Meta Muse, and Manus. Relying on a hosted VM platform to hold your working state carries real loss risk, as users saw when Manus had to wipe months of user data during its 2026 Meta acquisition unwind.',
					'Noura builds long-running agents directly into your local workspace through Orbs. Each Orb lives in your folder as plain Markdown instructions paired with persistent Markdown memory, so your agent’s rules and history stay on your disk alongside your notes. Orbs run on schedules or triggers (for instance, turning a fresh local meeting transcript into structured action items) using your own API keys, ChatGPT Plus/Pro sign-in, or local Ollama models.',
					'Every Orb runs inside Noura’s Rust kernel security loop under signed, scoped Grants that pin allowed folders, tools, and network hosts. When a run reads untrusted input from the web, a teammate’s edit, a plugin, or a browser tool, Noura’s Rule of Two taint tracking pauses outbound actions that carry workspace text until you review and approve them.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs view showing long-running agents working directly on local Markdown workspace files',
					caption:
						'Orbs keep their instructions and persistent memory in plain Markdown on your disk, governed by signed Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Choose Notion if real-time team editing, relational databases, browser access, and mature mobile apps outweigh per-seat pricing and cloud vendor lock-in.',
			'Choose TriliumNext if you want a free AGPL-3.0 self-hosted solo wiki with note cloning, hoisting, inline JS scripting, and a built-in web UI.',
			'Choose Noura if you want Notion-style daily clarity (Tasks, Projects, Calendar, local Meeting Transcription, and long-running Orbs) on plain Markdown files with MIT self-hosted or per-account E2EE sync.',
		],
		relatedLinks: [
			{ label: 'Noura vs. Notion', href: '/blog/noura-vs-notion/' },
			{ label: 'Noura vs. Trilium Notes', href: '/blog/noura-vs-trilium/' },
			{
				label: 'Best Trilium Notes alternatives',
				href: '/blog/best-trilium-notes-alternatives/',
			},
			{
				label: 'Why SQLite is a disposable cache in Noura',
				href: '/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Sandboxing AI agents with the Rule of Two',
				href: '/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: 'Can Trilium Notes replace Notion for team collaboration?',
				answer:
					'Not directly. TriliumNext is built around a single-user model with no real-time multi-user editing, comments, or granular team permissions. Notion handles live multiplayer collaboration out of the box.',
			},
			{
				question:
					'How do Notion and TriliumNext compare on offline access and exports?',
				answer:
					'TriliumNext works fully offline on desktop, though notes live inside a single SQLite database (document.db) that requires export before plain-text tools can read them. Notion is cloud-first with thin offline support, and exporting produces flattened Markdown and CSV bundles with UUID suffixes.',
			},
			{
				question:
					'Does TriliumNext include task management and Kanban boards like Notion?',
				answer:
					'No. TriliumNext ships #calendarRoot Day Notes, while task lists require importing showcase templates, defining promoted attributes like todoDate, and maintaining custom JavaScript scripts. Notion includes native task databases and Kanban board views.',
			},
			{
				question:
					'How much cheaper is self-hosting TriliumNext compared to Notion?',
				answer:
					'TriliumNext is free under AGPL-3.0, so you only pay for a small VPS or homelab machine. Notion Plus costs $10 per member per month yearly, and Business (required for full Notion AI and AI Meeting Notes) costs $20 per member per month yearly.',
			},
			{
				question:
					'When does Noura make more sense than both Notion and TriliumNext?',
				answer:
					'Pick Noura when you want a calmer native Rust desktop app with built-in Tasks, Projects, Calendar, free local Meeting Transcription, and long-running Orbs stored as plain Markdown files on disk, paired with optional MIT self-hosted or per-account E2EE sync.',
			},
		],
	},
	fr: {
		slug: 'notion-vs-trilium',
		title:
			'Notion vs Trilium Notes : confort infonuagique contre contrôle auto-hébergé',
		metaTitle: 'Notion vs Trilium Notes (TriliumNext) en 2026 | Noura',
		description:
			'Comparez Notion et Trilium Notes (TriliumNext) : nuage collaboratif, auto-hébergement, tâches, confidentialité, prix et le pont proposé par Noura.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Notion et Trilium Notes représentent deux philosophies opposées. Notion offre aux équipes des pages en blocs soignées, des bases relationnelles, des tableaux Kanban et l’édition simultanée dans un nuage propriétaire. TriliumNext (la continuation officielle de Trilium Notes sous licence AGPL-3.0) offre aux utilisateurs solo un serveur Docker auto-hébergé gratuit, une interface web et un arbre infini scriptable stocké dans une base SQLite locale.',
		heroVisual: {
			src: '/blog/notion-vs-trilium.webp',
			alt: 'Comparaison visuelle entre un espace infonuagique en blocs Notion et un arbre auto-hébergé Trilium Notes',
			caption:
				'Notion échange la maîtrise des données et un tarif par siège contre une collaboration immédiate ; TriliumNext échange le travail d’équipe et la finition contre l’auto-hébergement.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'cloud-vs-self-hosted',
				heading: 'Deux paris opposés sur l’endroit où vit votre travail',
				paragraphs: [
					'Choisir entre Notion et Trilium Notes revient à trancher une question simple : préférez-vous une plateforme hébergée collaborative ouverte dans n’importe quel navigateur cinq secondes après l’inscription, ou une base de connaissances personnelle auto-hébergée qui ne dépend que de votre ordinateur et de votre serveur ?',
					'Notion conserve tout sur sa propre infrastructure. Vous n’avez ni serveur à mettre à jour, ni version cliente à aligner, ni sauvegarde manuelle à gérer. En contrepartie, Notion détient les clés de chiffrement de vos pages, exécute son IA dans le nuage sur vos notes, reste limité hors ligne et facture par utilisateur dès qu’une équipe grandit.',
					'Trilium Notes repose sur l’hypothèse inverse. En juin 2025, son créateur @zadam a transféré le dépôt zadam/trilium à TriliumNext/Trilium, qui porte désormais la version officielle sous licence AGPL-3.0. TriliumNext tourne localement sur votre poste et s’accompagne gratuitement d’un serveur de synchronisation Docker et d’une interface web, le tout stocké dans un seul fichier SQLite nommé document.db.',
				],
			},
			{
				id: 'where-notion-wins',
				heading: 'Pourquoi équipes et indépendants choisissent encore Notion',
				paragraphs: [
					'Le succès de Notion tient à des qualités très concrètes. Ouvrir une page nouvelle est accueillant, la mise en page par blocs demande peu d’apprentissage et transformer une liste en base relationnelle, tableau Kanban, table ou calendrier ne prend que quelques clics.',
					'À plusieurs, Notion joue dans une autre catégorie que TriliumNext. Plusieurs collègues modifient une même fiche en temps réel, laissent des commentaires, assignent des tâches, mentionnent quelqu’un et ouvrent l’espace depuis n’importe quel navigateur, application de bureau, iPhone ou appareil Android sans rien déployer.',
					'La facture et la dépendance arrivent plus tard. Notion Plus coûte 10 $ par membre et par mois (facturation annuelle) avec seulement un essai limité de Notion AI ; l’accès complet à Notion AI et aux notes de réunion IA impose Notion Business à 20 $ par membre et par mois annuel (2 400 $ par an pour 10 personnes). Le mode hors ligne reste fragile face à une application locale, et exporter un espace complexe produit des archives Markdown et CSV aplaties pleines de suffixes UUID où les relations se brisent.',
				],
				figure: {
					src: '/blog/apps/notion.webp',
					alt: 'Page Notion d’une réunion quotidienne avec listes dépliables et graphique en barres des tâches par statut',
					caption:
						'Page Notion de point quotidien mêlant listes dépliables d’actions et graphique en barres des tâches classées par statut.',
					width: 1920,
					height: 1300,
				},
			},
			{
				id: 'where-triliumnext-wins',
				heading:
					'Pourquoi les profils soucieux de contrôle choisissent TriliumNext',
				paragraphs: [
					'TriliumNext attire les utilisateurs qui refusent les abonnements par siège ou le stockage de notes privées sur un serveur dont l’éditeur détient les clés. Déployer le conteneur Docker officiel fournit gratuitement la synchronisation multi-appareils et l’accès navigateur sous licence AGPL-3.0.',
					'Son arbre de notes permet des gestes absents de Notion. Le clonage affiche une même note sous plusieurs parents sans dupliquer son contenu : une modification apparaît partout aussitôt. Le hissage (hoisting) isole une branche comme racine temporaire de l’espace. TriliumNext inclut aussi CKEditor 5 pour une édition WYSIWYG riche, des notes journalières #calendarRoot automatiques, des attributs promus, des relations typées, l’API HTTP ETAPI et des scripts JavaScript directement intégrés aux notes.',
					'Ces atouts s’accompagnent de vraies frictions régulièrement signalées sur Reddit, Hacker News et GitHub :',
				],
				bullets: [
					'Enfermement SQLite et usage solo : toutes les notes vivent dans un seul fichier document.db au lieu de fichiers .md lisibles par grep, VS Code ou Git, sans édition collaborative en temps réel.',
					'Aucun gestionnaire de tâches natif : contrairement aux bases et tableaux intégrés de Notion, TriliumNext oblige à importer des modèles communautaires, ajouter des attributs promus comme todoDate et maintenir des scripts JavaScript.',
					'Synchronisation couplée aux versions et scripts cassants : les clients de bureau et le serveur doivent rester sur la même version pour synchroniser, et les refontes rapides de TriliumNext ont cassé d’anciens scripts personnels.',
					'Interface datée et retard mobile : l’interface CKEditor/Electron utilitaire paraît vieillotte face aux outils récents, l’application Android Capacitor ne synchronise pas en arrière-plan et aucune application iOS native officielle n’existe (web/PWA ou clients tiers uniquement).',
				],
				figure: {
					src: '/blog/apps/trilium.webp',
					alt: 'Interface bureau de TriliumNext avec arborescence de notes, éditeur riche, table des matières et vue mobile',
					caption:
						'Interface bureau de TriliumNext avec l’arborescence repliable, l’éditeur de texte riche, la table des matières à droite et la vue web mobile.',
					width: 1920,
					height: 1315,
				},
			},
			{
				id: 'side-by-side-comparison',
				heading: 'Comparatif côte à côte : Notion vs Trilium Notes (TriliumNext)',
				paragraphs: [
					'Notion et TriliumNext répondent rarement au même besoin : le premier mise sur la collaboration hébergée clé en main, le second sur l’auto-hébergement individuel.',
				],
				table: {
					headers: ['Critère', 'Notion', 'Trilium Notes (TriliumNext)'],
					rows: [
						[
							'Hébergement et maîtrise',
							'Nuage propriétaire géré par Notion ; l’éditeur détient les clés',
							'Client local + serveur Docker auto-hébergé gratuit (AGPL-3.0, maintenu sous TriliumNext/Trilium depuis juin 2025)',
						],
						[
							'Stockage et export',
							'Base infonuagique fermée ; l’export Markdown/CSV aplatit les relations et ajoute des UUID',
							'Base SQLite locale unique (document.db) ; pas de fichiers .md directs sur disque sans export',
						],
						[
							'Tâches, Kanban et bases',
							'Bases relationnelles, tableaux Kanban, vues tâches et calendriers liés intégrés',
							'Notes journalières #calendarRoot uniquement ; aucun gestionnaire de tâches natif (modèles, todoDate et scripts JS requis)',
						],
						[
							'Collaboration',
							'Édition simultanée en temps réel, commentaires, droits et partage invité',
							'Conçu pour un seul utilisateur ; pas d’édition d’équipe en temps réel',
						],
						[
							'Fiabilité hors ligne',
							'Application web infonuagique ; mode hors ligne restreint',
							'Accès local complet hors ligne sur bureau ; synchronisation dès que le serveur est joignable à version égale',
						],
						[
							'Interface et prise en main',
							'Éditeur en blocs soigné, accessible aux équipes non techniques',
							'Interface CKEditor 5 / Electron utilitaire et plus dense, pensée pour les utilisateurs techniques',
						],
						[
							'Mobile et accès web',
							'Application web et applications natives iOS et Android abouties',
							'Interface web auto-hébergée incluse ; app Android Capacitor sans synchro en arrière-plan ; aucune app iOS native officielle',
						],
						[
							'Extensibilité',
							'API REST publique, webhooks et intégrations dans un produit fermé',
							'Attributs promus, relations, ETAPI et scripts JS internes (exposés aux cassures entre versions)',
						],
						[
							'Confidentialité et chiffrement',
							'Chiffré en transit et au repos par l’éditeur (pas de bout en bout)',
							'Données sur votre propre matériel ; notes protégées optionnelles dans Trilium',
						],
						[
							'Tarification',
							'Forfait personnel gratuit ; Plus à 10 $/membre/mois annuel ; Business à 20 $/membre/mois annuel pour Notion AI complet et notes de réunion IA',
							'Gratuit et libre (vous ne payez que votre VPS ou votre serveur maison)',
						],
						[
							'IA et agents',
							'Notion AI dans le nuage sur les serveurs de l’éditeur',
							'Aucune IA ni moteur d’agents intégré ; scripts ETAPI maison uniquement',
						],
					],
				},
			},
			{
				id: 'the-gap-between-them',
				heading: 'Le compromis qu’aucun des deux ne supprime',
				paragraphs: [
					'En regardant les deux produits de près, on comprend vite pourquoi tant d’utilisateurs oscillent entre les deux. Notion offre des vues quotidiennes agréables pour les notes, les tâches, les projets et l’agenda, mais enferme toute votre mémoire dans une base infonuagique fermée facturée par siège. TriliumNext offre l’auto-hébergement libre à 0 $ de licence, mais vous enferme dans un seul fichier SQLite, impose une interface utilitaire vieillissante et demande des scripts JavaScript pour suivre des tâches.',
					'Aucun des deux ne laisse vos données dans un dossier de fichiers Markdown ordinaires tout en offrant une application de bureau calme pour les tâches, les projets, le calendrier et l’IA.',
				],
				diagram: {
					src: '/blog/diagrams/notion-vs-trilium-gap-fr.webp',
					alt: 'Comparatif en trois colonnes des compromis entre Notion, TriliumNext et Noura',
					caption: 'Notion cède la maîtrise des données pour le confort, TriliumNext cède l’ergonomie et les fichiers simples, et Noura réunit les deux en local.',
					width: 1840,
					height: 820,
				},
			},
			{
				id: 'noura-calm-local-files',
				heading:
					'Noura : la clarté de Notion sur de vrais fichiers Markdown, avec synchro libre',
				paragraphs: [
					'Si vous cherchez la clarté quotidienne de Notion sans abandonner l’indépendance que promet TriliumNext, Noura a été conçu pour faire le pont entre les deux.',
					'Dans Noura, chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et chat IA est enregistré comme fichier Markdown ou fichier ordinaire dans un seul dossier sur votre ordinateur. La base SQLite locale (index.sqlite) sert uniquement de cache de recherche jetable : supprimez-la et Noura reconstruit exactement le même espace à partir du disque. Vous pouvez copier le dossier sur un disque externe, l’ouvrir dans VS Code, le fouiller avec grep ou le versionner dans Git sans étape d’exportation.',
					'Le client de bureau est libre sous licence MIT et écrit nativement en Rust avec egui pour macOS, Windows et Linux. Le démarrage est vif, la mémoire reste légère et l’interface reste beaucoup plus sobre et reposante que l’enveloppe CKEditor/Electron de Trilium. Lorsque vous activez la synchronisation multi-appareils ou en équipe, chaque octet est chiffré de bout en bout sur votre appareil avant l’envoi. Auto-hébergez gratuitement le serveur officiel MIT sur SQLite ou PostgreSQL, ou utilisez notre synchronisation hébergée facturée par compte plutôt que par siège : Gratuit (100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, jusqu’à 20 membres). Précision importante avant de décider : les applications natives tournent aujourd’hui sur macOS, Windows et Linux, tandis que les versions mobiles restent sur la feuille de route.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Application de bureau Noura affichant une interface Rust sobre avec des dossiers Markdown ordinaires et une note ouverte',
					caption:
						'Noura offre une interface native apaisée sur de simples fichiers Markdown, évitant à la fois l’enfermement infonuagique de Notion et la base SQLite unique de Trilium.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-calendar-speech',
				heading:
					'Tâches, Projets, Calendrier et transcription de réunions locale intégrés',
				paragraphs: [
					'Dans Notion, les vues structurées sont prêtes d’emblée, mais les notes de réunion IA complètes exigent le forfait Business à 20 $/membre/mois. Dans TriliumNext, gérer ses tâches impose des modèles communautaires, des attributs promus comme todoDate et des scripts JavaScript.',
					'Noura livre ces outils quotidiens dès l’installation sous forme d’extensions WebAssembly officielles, activables par dossier et remplaçables sur la même frontière de permissions que les extensions tierces :',
				],
				bullets: [
					'Tâches avec les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes, enregistrées directement en fichiers lisibles dans votre dossier.',
					'Projets avec les vues Tableau, Liste et Fichiers pour réunir suivi Kanban et documentation au même endroit.',
					'Calendrier en vues mois, semaine et jour affichant vos tâches datées à côté de vos notes.',
					'Dictée vocale et Transcription de réunions en local (micro et audio système) écrivant des transcriptions Markdown consultables dans votre dossier, gratuitement dans l’application MIT et sans rien téléverser vers un serveur externe.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Vue Calendrier de Noura affichant les grilles mensuelles et d’agenda reliées aux tâches et notes locales',
					caption:
						'Calendrier, Tâches, Projets et Transcription locale de réunions fonctionnent comme extensions WebAssembly intégrées sur vos fichiers ordinaires.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'long-running-agents-orbs',
				heading:
					'Des agents durables intégrés (Orbs) sans confier votre mémoire à une VM dans le nuage',
				paragraphs: [
					'L’IA de Notion tourne dans le nuage sur des notes que Notion peut déchiffrer. Hors de Notion, l’année 2026 a fait passer l’IA du simple chat latéral aux agents persistants qui tournent sur la durée : démons locaux bricolés comme OpenClaw, ou agents hébergés sur machines virtuelles comme Claude Duet, Grok Bot, Meta Muse et Manus. Confier son contexte de travail à une plateforme d’agents hébergée expose à des pertes réelles, comme lors du rachat de Manus par Meta en 2026 où des mois de données utilisateurs ont dû être effacés.',
					'Noura intègre des agents durables directement dans votre dossier local avec les Orbs. Chaque Orb vit sous forme de consignes en Markdown accompagnées d’une mémoire Markdown persistante dans votre espace, si bien que les règles et l’historique de votre agent restent sur votre disque à côté de vos notes. Les Orbs s’exécutent sur horaire ou sur déclencheur (par exemple transformer une transcription locale de réunion en liste d’actions) avec vos propres clés API, votre compte ChatGPT Plus/Pro ou des modèles Ollama locaux.',
					'Chaque Orb tourne dans la boucle de sécurité du noyau Rust sous des Grants signés qui limitent ses dossiers, ses outils et ses hôtes réseau. Dès qu’une exécution lit une entrée non fiable issue du web, d’une modification d’un autre membre, d’une extension ou du navigateur, la règle des deux (Rule of Two) met en pause toute action sortante contenant du texte de votre espace jusqu’à votre approbation explicite.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Vue Chat IA et Orbs de Noura montrant des agents durables travaillant directement sur les fichiers Markdown locaux',
					caption:
						'Les Orbs gardent leurs consignes et leur mémoire persistante en Markdown sur votre disque, encadrés par des Grants signés et la règle des deux.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Choisissez Notion si l’édition collaborative en temps réel, les bases relationnelles, l’accès navigateur et des applications mobiles mûres passent avant le coût par siège et la dépendance au nuage.',
			'Choisissez TriliumNext si vous voulez un wiki personnel auto-hébergé gratuit sous licence AGPL-3.0 avec clonage de notes, hissage, scripts JS internes et interface web incluse.',
			'Choisissez Noura si vous voulez la clarté quotidienne de Notion (Tâches, Projets, Calendrier, Transcription locale et Orbs durables) sur de vrais fichiers Markdown avec synchro chiffrée MIT auto-hébergeable ou par compte.',
		],
		relatedLinks: [
			{ label: 'Noura vs Notion', href: '/fr/blog/noura-vs-notion/' },
			{ label: 'Noura vs Trilium Notes', href: '/fr/blog/noura-vs-trilium/' },
			{
				label: 'Meilleures alternatives à Trilium Notes',
				href: '/fr/blog/best-trilium-notes-alternatives/',
			},
			{
				label: 'Pourquoi SQLite est un cache jetable dans Noura',
				href: '/fr/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Isoler les agents IA avec la règle des deux',
				href: '/fr/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question:
					'Trilium Notes peut-il remplacer Notion pour collaborer en équipe ?',
				answer:
					'Pas directement. TriliumNext est pensé pour un seul utilisateur, sans édition simultanée multi-utilisateurs, commentaires ni permissions fines par rôle. Notion gère la collaboration en direct dès le départ.',
			},
			{
				question:
					'Comment Notion et TriliumNext se comparent-ils hors ligne et à l’export ?',
				answer:
					'TriliumNext fonctionne entièrement hors ligne sur bureau, mais ses notes vivent dans un seul fichier SQLite (document.db) qui demande un export pour les outils texte brut. Notion est infonuagique avec un mode hors ligne limité, et son export produit des archives Markdown et CSV aplaties remplies de suffixes UUID.',
			},
			{
				question:
					'TriliumNext inclut-il des tâches et tableaux Kanban comme Notion ?',
				answer:
					'Non. TriliumNext fournit les notes journalières #calendarRoot, mais gérer des tâches exige d’importer des modèles communautaires, de configurer des attributs promus comme todoDate et d’entretenir des scripts JavaScript. Notion propose des bases de tâches et vues Kanban natives.',
			},
			{
				question:
					'Combien économise-t-on en auto-hébergeant TriliumNext face à Notion ?',
				answer:
					'TriliumNext est gratuit sous licence AGPL-3.0 : vous payez uniquement votre petit VPS ou matériel maison. Notion Plus coûte 10 $/membre/mois annuel, et Business (requis pour Notion AI complet et les notes de réunion IA) coûte 20 $/membre/mois annuel.',
			},
			{
				question:
					'Dans quel cas Noura a-t-il plus de sens que Notion et TriliumNext ?',
				answer:
					'Choisissez Noura quand vous voulez une application de bureau native en Rust plus calme, avec Tâches, Projets, Calendrier, Transcription locale gratuite et Orbs durables enregistrés en fichiers Markdown ordinaires sur disque, avec synchronisation chiffrée MIT auto-hébergeable ou facturée par compte.',
			},
		],
	},
	es: {
		slug: 'notion-vs-trilium',
		title:
			'Notion vs. Trilium Notes: colaboración en la nube frente a control autoalojado',
		metaTitle: 'Notion vs. Trilium Notes (TriliumNext) en 2026 | Noura',
		description:
			'Compara Notion y Trilium Notes (TriliumNext) en bases en la nube frente a SQLite autoalojado, tareas, privacidad, precios y cómo Noura une ambos enfoques.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Notion y Trilium Notes ocupan extremos opuestos en el diseño de espacios de trabajo. Notion ofrece a los equipos páginas por bloques pulidas, bases de datos relacionales, tableros Kanban y edición simultánea en tiempo real dentro de una nube propietaria. TriliumNext (la continuación oficial activa de Trilium Notes bajo AGPL-3.0) ofrece a usuarios individuales avanzados un servidor Docker autoalojado gratuito, interfaz web y un árbol infinito programable dentro de una base SQLite local.',
		heroVisual: {
			src: '/blog/notion-vs-trilium.webp',
			alt: 'Comparación visual entre bloques de un espacio en la nube de Notion y un árbol de conocimiento autoalojado de Trilium Notes',
			caption:
				'Notion intercambia custodia de datos y cobro por asiento por colaboración sin mantenimiento; TriliumNext intercambia funciones de equipo y acabado moderno por control autoalojado.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'cloud-vs-self-hosted',
				heading: 'Dos apuestas opuestas sobre dónde vive tu espacio de trabajo',
				paragraphs: [
					'Comparar Notion y Trilium Notes se resume en una decisión: elegir entre una plataforma alojada colaborativa que funciona en cualquier navegador cinco segundos después de registrarte, o una base de conocimiento personal autoalojada que responde solo a tu computadora y tu servidor.',
					'Notion guarda todo en su propia infraestructura en la nube. Nunca actualizas un servidor, alineas versiones de cliente ni haces respaldos manuales. A cambio, Notion conserva las claves de cifrado de tus páginas, ejecuta IA en la nube sobre las notas en sus servidores, limita el trabajo sin conexión y cobra por asiento en cuanto el equipo crece.',
					'Trilium Notes parte de la premisa opuesta. En junio de 2025, su autor original @zadam cedió zadam/trilium a TriliumNext/Trilium, que hoy lleva adelante la continuación oficial bajo licencia AGPL-3.0. TriliumNext corre localmente en tu escritorio y se acompaña de un servidor Docker autoalojado gratuito y una interfaz web, guardando cada nota, atributo y adjunto dentro de un solo archivo SQLite llamado document.db.',
				],
			},
			{
				id: 'where-notion-wins',
				heading: 'Por qué equipos y usuarios individuales siguen eligiendo Notion',
				paragraphs: [
					'Notion se ganó su popularidad por motivos prácticos. Abrir una página nueva resulta amigable, dar formato por bloques apenas exige aprender sintaxis, y convertir una lista en base de datos relacional, tablero Kanban, tabla o vista de calendario toma pocos clics.',
					'En trabajo colaborativo, Notion juega en otra liga respecto a TriliumNext. Varios compañeros pueden editar la misma especificación a la vez, dejar comentarios en línea, asignar tareas, mencionar colegas y abrir el espacio desde cualquier navegador, app de escritorio, iPhone o Android sin configurar infraestructura.',
					'La factura y la dependencia llegan después. Notion Plus cuesta $10 por miembro al mes en facturación anual y solo incluye una prueba limitada de Notion AI; Notion AI completo y AI Meeting Notes exigen Notion Business a $20 por miembro al mes anual ($2,400 al año para un equipo de 10 personas). El trabajo sin conexión sigue siendo limitado frente a aplicaciones locales de escritorio, y exportar un espacio complejo produce archivos Markdown y tablas CSV aplanados llenos de sufijos UUID que rompen las relaciones entre bases.',
				],
				figure: {
					src: '/blog/apps/notion.webp',
					alt: 'Página de Notion mostrando una nota de reunión diaria con listas desplegables de acciones y un gráfico de barras de tareas por estado',
					caption:
						'Una página de reunión diaria en Notion que combina listas desplegables de acciones con un gráfico de barras integrado para seguir tareas por estado.',
					width: 1920,
					height: 1300,
				},
			},
			{
				id: 'where-triliumnext-wins',
				heading: 'Por qué los perfiles técnicos preocupados por privacidad eligen TriliumNext',
				paragraphs: [
					'TriliumNext atrae a quienes no quieren pagar renta por asiento en la nube ni dejar notas privadas en un servidor donde el proveedor guarda las claves. Correr el contenedor Docker oficial brinda sincronización entre dispositivos y acceso desde navegador sin costo de software bajo AGPL-3.0.',
					'Su árbol de notas hace cosas que las páginas de Notion no pueden. La clonación permite que una sola nota aparezca bajo varias ramas padre sin duplicar contenido, de modo que cualquier edición se refleja en todas partes al instante. El hoisting convierte cualquier subárbol en la raíz enfocada del espacio. También incluye CKEditor 5 para edición WYSIWYG, notas diarias #calendarRoot integradas, atributos promovidos, relaciones tipadas, una API HTTP (ETAPI) y scripts JavaScript dentro de las propias notas.',
					'Esas ventajas traen compromisos cotidianos que aparecen una y otra vez en Reddit, Hacker News y GitHub:',
				],
				bullets: [
					'Dependencia de SQLite para un solo usuario: todas las notas viven en un único archivo document.db en lugar de archivos .md simples que puedas buscar con grep, abrir en VS Code o seguir con diffs de Git, y no ofrece colaboración multiusuario en tiempo real.',
					'Sin gestor de tareas nativo: a diferencia de las bases de datos y tableros de tareas integrados en Notion, TriliumNext no trae un sistema oficial de tareas. Llevar pendientes exige plantillas comunitarias, atributos promovidos como todoDate y scripts JavaScript propios.',
					'Sincronización atada a la versión y scripts frágiles: los clientes de escritorio y el servidor autoalojado deben compartir exactamente la misma versión para sincronizar, y las refactorizaciones rápidas de TriliumNext han roto scripts personales antiguos.',
					'Interfaz anticuada y brecha móvil: la interfaz utilitaria CKEditor/Electron se siente más vieja que las herramientas modernas, la app de Android en Capacitor carece de sincronización en segundo plano y todavía no existe una app nativa oficial para iOS (solo web/PWA o clientes de terceros).',
				],
				figure: {
					src: '/blog/apps/trilium.webp',
					alt: 'Interfaz de escritorio de TriliumNext con el árbol jerárquico de notas, editor de texto enriquecido, tabla de contenidos y vista móvil',
					caption:
						'Interfaz de escritorio de TriliumNext con árbol de notas plegable, editor de texto enriquecido, tabla de contenidos a la derecha y vista web móvil.',
					width: 1920,
					height: 1315,
				},
			},
			{
				id: 'side-by-side-comparison',
				heading: 'Cara a cara: Notion vs. Trilium Notes (TriliumNext)',
				paragraphs: [
					'Notion y TriliumNext rara vez compiten por el mismo perfil: uno optimiza la colaboración gestionada en equipo y el otro el conocimiento personal autoalojado.',
				],
				table: {
					headers: ['Dimensión', 'Notion', 'Trilium Notes (TriliumNext)'],
					rows: [
						[
							'Alojamiento y custodia',
							'Nube propietaria alojada por Notion; el proveedor tiene las claves',
							'Escritorio local + servidor Docker autoalojado gratuito (AGPL-3.0, mantenido en TriliumNext/Trilium desde junio de 2025)',
						],
						[
							'Almacenamiento y exportación',
							'Base cerrada en la nube; exportar a Markdown/CSV aplana relaciones y añade sufijos UUID',
							'Una sola base SQLite local (document.db); no guarda archivos .md directos en disco sin exportar',
						],
						[
							'Tareas, Kanban y bases de datos',
							'Bases relacionales, tableros Kanban, vistas de tareas y calendarios vinculados integrados',
							'Solo notas diarias #calendarRoot integradas; sin gestor nativo de tareas (requiere plantillas, todoDate y scripts JS)',
						],
						[
							'Colaboración',
							'Edición simultánea en tiempo real, comentarios, permisos y acceso a invitados',
							'Diseño para un solo usuario; sin edición en equipo en tiempo real',
						],
						[
							'Fiabilidad sin conexión',
							'Aplicación web centrada en la nube; soporte limitado sin conexión',
							'Acceso completo sin conexión en escritorio; sincroniza al conectar con un servidor de la misma versión',
						],
						[
							'Interfaz y uso diario',
							'Interfaz pulida por bloques con curva rápida para equipos no técnicos',
							'Interfaz CKEditor 5 / Electron utilitaria y densa pensada para usuarios avanzados',
						],
						[
							'Acceso móvil y web',
							'Aplicación web más apps nativas pulidas para iOS y Android',
							'Interfaz web autoalojada incluida; app Android Capacitor sin sincronización en segundo plano; sin app iOS nativa oficial',
						],
						[
							'Extensibilidad',
							'API REST pública, webhooks e incrustaciones dentro de un producto cerrado',
							'Atributos promovidos, relaciones, ETAPI y scripts JS integrados (expuestos a roturas entre cambios rápidos)',
						],
						[
							'Privacidad y cifrado',
							'Cifrado en tránsito y en reposo por el proveedor (no de extremo a extremo)',
							'Los datos viven en tu hardware; notas protegidas opcionales dentro de Trilium',
						],
						[
							'Precios',
							'Plan personal gratuito; Plus $10/miembro/mes anual; Business $20/miembro/mes anual para Notion AI completo y AI Meeting Notes',
							'Gratuito y código abierto (solo pagas tu VPS o servidor casero)',
						],
						[
							'IA y agentes',
							'Notion AI en la nube procesando el espacio en servidores del proveedor',
							'Sin IA ni entorno de agentes integrado; solo scripts ETAPI propios',
						],
					],
				},
			},
			{
				id: 'the-gap-between-them',
				heading: 'El compromiso que ninguna de las dos herramientas resuelve',
				paragraphs: [
					'Mirar ambas opciones de cerca explica por qué tanta gente salta de una a otra. Notion ofrece vistas diarias claras para notas, tareas, proyectos y calendario, pero encierra toda tu base de conocimiento en una base cerrada en la nube con cobro por asiento. TriliumNext ofrece autoalojamiento abierto sin suscripciones, pero te encierra en un único archivo SQLite, te pide convivir con una interfaz utilitaria anticuada y te obliga a mantener scripts JavaScript solo para llevar una lista de tareas.',
					'Ninguna de las dos te deja guardar archivos Markdown simples en una carpeta normal mientras ofrece un espacio de escritorio nativo y sereno para tareas, proyectos, calendario e IA.',
				],
				diagram: {
					src: '/blog/diagrams/notion-vs-trilium-gap-es.webp',
					alt: 'Comparación en tres columnas de los compromisos de Notion, TriliumNext y Noura',
					caption:
						'Notion cambia propiedad por comodidad, TriliumNext cambia ergonomía y portabilidad de archivos por autoalojamiento, y Noura conserva archivos simples con flujos integrados.',
					width: 1840,
					height: 820,
				},
			},
			{
				id: 'noura-calm-local-files',
				heading:
					'Noura: la claridad de Notion sobre archivos locales simples con sincronización MIT autoalojada',
				paragraphs: [
					'Si te gusta la claridad diaria de Notion y la independencia frente a nubes propietarias de TriliumNext, Noura ocupa justo ese punto intermedio.',
					'Cada nota, tarea, ficha de proyecto, entrada de calendario, transcripción de reunión y chat de IA en Noura se guarda como un archivo Markdown o común dentro de una carpeta en tu disco. SQLite (index.sqlite) actúa estrictamente como una caché local desechable para búsquedas: bórrala y Noura reconstruye el mismo estado desde tus archivos. Puedes copiar tu espacio a otro disco, inspeccionarlo en VS Code, buscar con grep desde la terminal o versionarlo en Git sin exportar nada.',
					'El cliente de escritorio es código abierto bajo licencia MIT y está escrito de forma nativa en Rust con egui para macOS, Windows y Linux. Arranca rápido, consume poca memoria y ofrece una interfaz despejada frente a la carcasa CKEditor/Electron de Trilium. Cuando quieres sincronizar entre dispositivos o con un equipo, cada byte se cifra de extremo a extremo en tu dispositivo antes de subirse. Puedes autoalojar el servidor oficial MIT en SQLite o PostgreSQL sin costo de licencia, o usar sincronización cifrada alojada facturada por cuenta en lugar de por asiento: Gratuito (100 MB, 1 espacio, hasta 4 miembros), Standard ($4/mes anual o $5/mes mensual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual o $10/mes mensual, 10 GB, hasta 20 miembros). Un matiz importante a tener presente: hoy existen apps nativas para macOS, Windows y Linux, mientras que los clientes móviles siguen en la hoja de ruta.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Aplicación de escritorio de Noura mostrando una interfaz nativa limpia en Rust con carpetas Markdown simples y una nota abierta',
					caption:
						'Noura ofrece una interfaz nativa tranquila sobre archivos Markdown comunes, evitando tanto el encierro en la nube de Notion como la base SQLite única de Trilium.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-calendar-speech',
				heading:
					'Tareas, Proyectos, Calendario y transcripción local de reuniones integrados',
				paragraphs: [
					'En Notion tienes flujos estructurados desde el primer día, aunque AI Meeting Notes completo queda detrás del plan Business de $20/miembro/mes. En TriliumNext, las tareas exigen plantillas comunitarias, atributos promovidos como todoDate y código JavaScript de enlace.',
					'Noura incluye estos flujos oficiales de serie como plugins WebAssembly opcionales y reemplazables, ejecutados sobre la misma frontera de capacidades que cualquier plugin de terceros:',
				],
				bullets: [
					'Tareas con vistas Hoy, Próximos 7 días, Todas y Mis listas, guardadas directamente como archivos comunes del espacio.',
					'Proyectos con vistas Tablero, Lista y Archivos para que el seguimiento Kanban y los documentos del proyecto vivan lado a lado.',
					'Calendario con vistas mensual, semanal y diaria que muestran tus tareas con fecha junto a tus notas.',
					'Dictado local y Transcripción de reuniones en el dispositivo capturando micrófono y audio del sistema directo a Markdown buscable en tu carpeta, gratis dentro de la app MIT y sin subir audio a servidores externos.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Vista Calendario de Noura mostrando cuadrículas mensuales y de agenda junto a tareas y notas en un espacio Markdown local',
					caption:
						'Calendario, Tareas, Proyectos y Transcripción local de reuniones vienen como plugins WebAssembly oficiales respaldados por archivos comunes en tu carpeta.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'long-running-agents-orbs',
				heading:
					'Agentes persistentes integrados (Orbs) sin entregar tu memoria a una VM en la nube',
				paragraphs: [
					'La IA de Notion corre en la nube de Notion sobre notas que Notion puede descifrar. Fuera de Notion, 2026 llevó la IA mucho más allá de simples paneles de chat hacia agentes persistentes que trabajan a largo plazo: demonios locales caseros como OpenClaw o agentes en máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus. Confiar tu estado de trabajo a una plataforma alojada en VM implica riesgos concretos de pérdida, como ocurrió cuando Manus tuvo que borrar meses de datos de usuarios durante el cierre de su compra por Meta en 2026.',
					'Noura integra agentes persistentes directamente en tu espacio local mediante Orbs. Cada Orb vive en tu carpeta como instrucciones en Markdown simple junto a una memoria persistente en Markdown, así que las reglas y el historial de tu agente permanecen en tu disco junto a tus notas. Los Orbs corren por horarios o disparadores (por ejemplo, convertir una transcripción local recién grabada en elementos de acción estructurados) con tus propias claves de API, inicio de sesión de ChatGPT Plus/Pro o modelos locales de Ollama.',
					'Cada Orb corre dentro del bucle de seguridad del núcleo en Rust bajo permisos firmados (Grants) acotados que fijan carpetas, herramientas y hosts permitidos. Cuando una ejecución lee entrada no confiable de la web, de una edición de un compañero, de un plugin o del navegador, el seguimiento de contaminación de la Regla de dos pausa las acciones salientes que lleven texto del espacio hasta que las revises y apruebes.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Vista de chat de IA y Orbs de Noura mostrando agentes persistentes trabajando directamente sobre archivos Markdown locales',
					caption:
						'Los Orbs guardan sus instrucciones y memoria persistente en Markdown simple en tu disco, regidos por permisos firmados y comprobaciones de la Regla de dos.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Elige Notion si la edición colaborativa en tiempo real, las bases de datos relacionales, el acceso desde navegador y las apps móviles maduras pesan más que el pago por asiento y la dependencia de la nube.',
			'Elige TriliumNext si buscas un wiki personal autoalojado gratuito bajo AGPL-3.0 con clonación de notas, hoisting, scripts JS integrados e interfaz web incluida.',
			'Elige Noura si quieres la claridad diaria de Notion (Tareas, Proyectos, Calendario, Transcripción local de reuniones y Orbs persistentes) sobre archivos Markdown simples con sincronización E2EE MIT autoalojada o cobrada por cuenta.',
		],
		relatedLinks: [
			{ label: 'Noura vs. Notion', href: '/es/blog/noura-vs-notion/' },
			{ label: 'Noura vs. Trilium Notes', href: '/es/blog/noura-vs-trilium/' },
			{
				label: 'Mejores alternativas a Trilium Notes',
				href: '/es/blog/best-trilium-notes-alternatives/',
			},
			{
				label: 'Por qué SQLite es una caché desechable en Noura',
				href: '/es/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Aislar agentes de IA con la Regla de dos',
				href: '/es/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: '¿Trilium Notes puede reemplazar a Notion para trabajar en equipo?',
				answer:
					'No directamente. TriliumNext está diseñado alrededor de un modelo de usuario único, sin edición simultánea multiusuario, comentarios ni permisos detallados por equipo. Notion resuelve la colaboración en vivo desde el inicio.',
			},
			{
				question:
					'¿Cómo se comparan Notion y TriliumNext en uso sin conexión y exportación?',
				answer:
					'TriliumNext funciona completamente sin conexión en escritorio, aunque las notas viven dentro de un solo archivo SQLite (document.db) que requiere exportar antes de que herramientas de texto plano puedan leerlas. Notion prioriza la nube con soporte sin conexión limitado, y su exportación genera paquetes Markdown y CSV aplanados con sufijos UUID.',
			},
			{
				question:
					'¿TriliumNext incluye gestión de tareas y tableros Kanban como Notion?',
				answer:
					'No. TriliumNext incluye notas diarias #calendarRoot, mientras que las listas de tareas exigen importar plantillas comunitarias, definir atributos promovidos como todoDate y mantener scripts JavaScript propios. Notion incluye bases de datos de tareas y tableros Kanban nativos.',
			},
			{
				question:
					'¿Cuánto más barato resulta autoalojar TriliumNext frente a Notion?',
				answer:
					'TriliumNext es gratuito bajo AGPL-3.0, así que solo pagas un VPS pequeño o tu servidor casero. Notion Plus cuesta $10 por miembro al mes en pago anual, y Business (necesario para Notion AI completo y AI Meeting Notes) cuesta $20 por miembro al mes en pago anual.',
			},
			{
				question:
					'¿Cuándo tiene más sentido Noura que Notion y TriliumNext?',
				answer:
					'Elige Noura cuando buscas una aplicación de escritorio nativa en Rust más tranquila, con Tareas, Proyectos, Calendario, Transcripción local gratuita y Orbs persistentes guardados como archivos Markdown simples en disco, junto a sincronización E2EE MIT opcional autoalojada o por cuenta.',
			},
		],
	},
};
