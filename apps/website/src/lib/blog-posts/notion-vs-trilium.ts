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
				example: {
					beforeTitle: 'What you give up with each choice',
					beforeCode: [
						'Notion:',
						'  + Polished tasks, boards, and zero-ops setup',
						'  - Vendor holds keys, cloud AI over notes, $10-$20/seat/mo, messy exports',
						'',
						'TriliumNext:',
						'  + AGPL-3.0 self-hosted Docker sync and deep tree cloning',
						'  - Locked in document.db SQLite, JS hacks for tasks, dated UI, no iOS app',
					].join('\n'),
					afterTitle: 'What Noura puts in one local folder',
					afterPoints: [
						'Plain Markdown files on disk with a disposable SQLite search cache you can delete and rebuild anytime.',
						'Calm native Rust + egui desktop app with built-in Tasks, Projects, Calendar, Dictation, and Meeting Transcription.',
						'MIT open-source client and official E2EE sync server, plus hosted plans priced per account instead of per seat.',
					],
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
				example: {
					beforeTitle: 'Ce que vous cédez avec chaque choix',
					beforeCode: [
						'Notion :',
						'  + Tâches, tableaux et mise en route immédiate',
						'  - Clés chez l’éditeur, IA dans le nuage, 10 à 20 $/siège/mois, exports fragiles',
						'',
						'TriliumNext :',
						'  + Synchro Docker libre AGPL-3.0 et clonage dans l’arbre',
						'  - Tout dans document.db (SQLite), bricolage JS pour les tâches, UI datée, pas d’app iOS',
					].join('\n'),
					afterTitle: 'Ce que Noura réunit dans un seul dossier local',
					afterPoints: [
						'Fichiers Markdown ordinaires sur disque, avec un index SQLite jetable reconstructible à tout moment.',
						'Application de bureau native en Rust et egui, calme et rapide, avec Tâches, Projets, Calendrier, Dictée et Transcription inclus.',
						'Client et serveur de synchronisation chiffrée de bout en bout libres sous licence MIT, ou forfaits hébergés facturés par compte.',
					],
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
					'Tâches avec les vues Today, Next 7 days, All et My lists, enregistrées directement en fichiers lisibles dans votre dossier.',
					'Projets avec les vues Board, List et Files pour réunir suivi Kanban et documentation au même endroit.',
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
};
