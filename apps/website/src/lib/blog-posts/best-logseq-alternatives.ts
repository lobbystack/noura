import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'best-logseq-alternatives',
		title: 'The 7 best Logseq alternatives in 2026',
		metaTitle: '7 Best Logseq Alternatives in 2026 | Noura',
		description:
			'Comparing the 7 best Logseq alternatives after the 2026 SQLite DB shift: Noura, Obsidian, Tana, SiYuan, TriliumNext, Anytype, and Roam Research.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '10 min read',
		author: 'Noura Team',
		lead: 'When Logseq launched its SQLite-backed Logseq 2.0 Beta on July 13, 2026 and placed plain-Markdown Logseq OG in maintenance mode, thousands of users started looking for Logseq alternatives. Some want their notes back in ordinary Markdown files; others want typed supertags or self-hosted servers without perpetual beta bugs. These seven Logseq DB alternatives cover the main paths worth considering in 2026.',
		heroVisual: {
			src: '/blog/best-logseq-alternatives-en.webp',
			alt: 'Visual overview of the 7 best Logseq alternatives in 2026 for Markdown files, supertags, and self-hosting',
			caption:
				'Seven focused alternatives to Logseq 2.0 DB and Logseq OG, grouped by file format, open-source license, and workflow style.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-people-leave-logseq-in-2026',
				heading: 'Why users are shopping for Logseq DB alternatives in 2026',
				paragraphs: [
					'Logseq still deserves credit for what it does well: fast block outlining, daily journals, Datalog queries, typed classes in DB mode, and AGPL-3.0 open-source code. If you like writing inside nested bullets and keeping everything inside a single SQLite graph, Logseq 2.0 can work.',
					'Most people searching for the best Logseq alternatives today hit the same practical walls after the July 13, 2026 split. Moving canonical state to SQLite broke Syncthing, Git, and iCloud file sync, raising real fear of single-file database corruption. Markdown Mirror exports only one way, overwriting external edits and causing CPU spikes on large graphs. Legacy Markdown plugins broke during the DB rewrite, long-form documents still feel awkward inside a bullet-only outliner, and Logseq still lacks built-in offline meeting transcription and persistent AI agents.',
					'These seven tools cover the real paths depending on what drew you to Logseq: plain Markdown files, structured supertags, or self-hosting.',
				],
				table: {
					headers: ['Alternative', 'Storage and license', 'Best fit'],
					rows: [
						[
							'1. Noura',
							'Plain Markdown folder + disposable SQLite cache; MIT (desktop & sync server)',
							'Plain Markdown ownership with native Rust Tasks, Projects, Calendar, offline transcription, and Orbs',
						],
						[
							'2. Obsidian',
							'Plain Markdown vault; closed source (free desktop/mobile, paid sync)',
							'Pure Markdown note-takers who need iOS/Android today and want 2,000+ community plugins',
						],
						[
							'3. Tana',
							'Cloud database; closed source (Free tier, Pro from ~$15–$20/mo yearly)',
							'Power users who want Logseq DB supertags and outliner speed in a polished cloud app',
						],
						[
							'4. SiYuan',
							'Local JSON (.sy) files + SQLite index; AGPL-3.0 (paid sync connectors)',
							'Open-source block outliners who want built-in databases, PDF annotations, and flashcards',
						],
						[
							'5. TriliumNext',
							'SQLite database; AGPL-3.0 (100% free, no paid tiers)',
							'Self-hosters who prefer deep hierarchical note trees, note cloning, and scripting',
						],
						[
							'6. Anytype',
							'Local-first E2EE object store; source-available ASAL (any-sync MIT)',
							'Privacy-minded users wanting typed objects, mobile apps, and encrypted P2P sync',
						],
						[
							'7. Roam Research',
							'Cloud database; closed source ($15/mo or $165/yr, no free tier)',
							'Veteran block-outliner purists committed to Roam’s original daily-note model',
						],
					],
				},
				figure: {
					src: '/blog/apps/logseq.webp',
					alt: 'Logseq desktop interface showing the daily journal outliner with nested bullets and bracketed page links',
					caption:
						'Logseq daily journal view with sidebar links to Whiteboards, Flashcards, and Graph view, plus nested outliner bullets connected by double brackets.',
					width: 983,
					height: 847,
				},
			},
			{
				id: 'noura',
				heading: '1. Noura: plain Markdown files, native workflows, and MIT sync',
				paragraphs: [
					'Noura is the clearest match if you loved Logseq’s plain-file promise and rejected the July 2026 SQLite shift. Every note, task, project brief, calendar entry, meeting transcript, and AI chat sits as an ordinary Markdown or workspace file inside one folder on your disk. Noura still keeps a local SQLite index (index.sqlite) for fast search and views, and treats it strictly as a disposable cache outside canonical state. Delete index.sqlite anytime and Noura rebuilds the exact same workspace from disk. External edits from VS Code, Neovim, Git, or Syncthing stay safe behind BLAKE3 revision checks, and unchanged notes remain byte-for-byte identical.',
					'Built natively in Rust and egui for macOS, Windows, and Linux, Noura starts faster and uses less memory than Electron apps, with a calmer interface than a query-heavy outliner. Its Rust core handles files, search, and a visual Markdown editor for full documents, while eight optional first-party WebAssembly plugins toggle on per folder: Tasks (Today, Next 7 days, All, My lists), Projects (Board, List, Files), Calendar (month, week, and day views with dated tasks), Graph, local on-device Dictation and Meeting Transcription, Chat, and Orbs.',
					'Both the desktop client and the official end-to-end encrypted sync server are open source under the MIT license. Offline desktop use is free forever with no account. Hosted E2EE sync includes a Free tier (100 MB, 1 workspace, up to 4 members), Standard at $4/month billed yearly ($5 monthly, 1 GB, up to 20 members), and Plus at $8/month billed yearly ($10 monthly, 10 GB, 10 workspaces, up to 20 members), or you can self-host the MIT sync server on SQLite or PostgreSQL for $0. The main trade-offs today: Noura is document-first rather than a strict block outliner with Datalog queries, and mobile apps are still on the roadmap while macOS, Windows, and Linux ship now.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop app showing a plain Markdown workspace folder next to an open note',
					caption:
						'Noura keeps every note, task, project, calendar item, and transcript as ordinary Markdown files inside one folder you own.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'noura-orbs',
				heading: 'Built-in long-running agents in Noura (Orbs)',
				paragraphs: [
					'Another reason Logseq feels stuck in an earlier era is how AI changed in 2026. People moved past single-turn chat boxes toward persistent, long-running agents that run on schedules or triggers and keep memory across weeks. Tools like OpenClaw proved that model locally, while cloud VM platforms like Claude Duet, Grok Bot, Meta Muse, and Manus hosted persistent agents on vendor infrastructure. Relying on a vendor VM comes with real risk: Manus had to wipe months of user data during its 2026 Meta unwind.',
					'Noura builds persistent agents straight into your folder as Orbs. Each Orb runs from plain Markdown instructions and stores persistent Markdown memory beside your notes, waking up on schedules, on demand, or on workspace events like a finished meeting transcript. Prompt wording cannot stop prompt injection, so the Rust kernel enforces scoped Grants and Rule of Two taint tracking, pausing risky outbound calls whenever private files mix with untrusted input. Orbs work with your own API keys (BYOK), ChatGPT Plus or Pro, or local Ollama models.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown workspace files',
					caption:
						'Noura Orbs keep instructions and persistent memory in plain Markdown inside your folder, guarded by scoped Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'obsidian',
				heading: '2. Obsidian: plain Markdown vault with 2,000+ community plugins',
				paragraphs: [
					'Obsidian has long been the closest neighbor to Logseq OG for people who insist on plain Markdown files in a local folder. Opening your Logseq OG Markdown directory in Obsidian works with minimal cleanup, and mature apps already ship across macOS, Windows, Linux, iOS, and Android. Community plugins such as Outliner, Dataview, and Tasks let you recreate much of a Logseq daily-note setup.',
					'The catch is maintenance and licensing. Obsidian is a closed-source Electron app with no official self-hosted sync server; Obsidian Sync has no free tier ($4/month yearly for Standard, $8/month yearly for Plus). Running tasks, calendars, meeting transcription, or persistent agents requires installing and maintaining a stack of community plugins, often with inline emoji syntax for due dates and priorities. If iOS and Android apps on plain Markdown files are your top requirement today, Obsidian is hard to beat; if you want MIT open-source code, free or self-hosted sync, and native workflows out of the box, look elsewhere.',
				],
				figure: {
					src: '/blog/apps/obsidian.webp',
					alt: 'Obsidian desktop interface in dark mode with file tree, Markdown note, graph view, and linked mentions',
					caption:
						'Obsidian in dark mode with the file and tag sidebar, a Markdown note open beside the graph view, and outline and backlinks panels on the right.',
					width: 1920,
					height: 1018,
				},
			},
			{
				id: 'tana',
				heading: '3. Tana: structured outliner and supertags in the cloud',
				paragraphs: [
					'If the reason you followed Logseq 2.0 DB was typed classes, property inheritance, and structured outliner queries, Tana is the cleanest match. Every bullet in Tana can carry supertags (reusable schemas with typed fields), live search views, and built-in meeting capture without waiting through beta database migrations.',
					'Tana makes the opposite trade-off from local-first Markdown apps. It is closed source, cloud-hosted, and does not keep an editable folder of plain Markdown files on your drive. Pricing starts with a capped Free tier, moving to roughly $15 to $20/month billed annually on Pro plans and $30+/user/month for Business teams. Pick it when supertags and outliner speed matter more to you than offline file ownership.',
				],
				figure: {
					src: '/blog/apps/tana.webp',
					alt: 'Tana desktop interface showing a structured outline document with inline highlights and a right-hand comments panel',
					caption:
						'Tana displaying a structured document outline with field-style bullets and inline highlights next to a threaded team discussions panel.',
					width: 1920,
					height: 1016,
				},
			},
			{
				id: 'siyuan',
				heading: '4. SiYuan: open-source, self-hosted block knowledge base',
				paragraphs: [
					'SiYuan is an AGPL-3.0 open-source, local-first PKM tool built around block-level references, transclusion, and structured attributes. For Logseq users who want built-in databases, PDF highlighting, spaced-repetition flashcards, and a self-hosted Docker web interface alongside desktop and mobile apps, SiYuan covers a wide range of research habits.',
					'Look closely at storage before migrating. SiYuan saves documents as JSON files with a .sy extension backed by a local SQLite database, so you cannot edit notes as plain Markdown in VS Code, Neovim, or Git. It also warns against syncing its workspace with Syncthing or Dropbox to avoid corruption, and unlocks official S3/WebDAV sync or SiYuan Cloud through paid one-time or cloud plans.',
				],
				figure: {
					src: '/blog/apps/siyuan.webp',
					alt: 'SiYuan desktop and mobile interfaces showing tabbed docs, outline, block editor, graph view, and backlinks',
					caption:
						'SiYuan with tabbed documents, a nested document tree and outline on the left, block editor in the center, graph and backlinks on the right, and a dark mobile view.',
					width: 1920,
					height: 1116,
				},
			},
			{
				id: 'triliumnext',
				heading: '5. TriliumNext: open-source hierarchical tree with note cloning',
				paragraphs: [
					'After the original Trilium Notes creator archived the project, the community carried it forward as TriliumNext under the AGPL-3.0 license. TriliumNext handles very large personal knowledge bases organized in deep hierarchical trees, with note cloning (placing one note under multiple parent branches), custom JavaScript scripting, math and diagram support, and a built-in self-hosted web server at $0 with no paid tiers.',
					'Because TriliumNext stores every note inside a single SQLite database, it will not help people leaving Logseq to get back to plain Markdown folders. Its interface favors dense technical utility over a calm writing space, and it centers on trees over daily journal streams.',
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
				id: 'anytype',
				heading: '6. Anytype: local-first encrypted object graph',
				paragraphs: [
					'Anytype shares the typed-object ambition of Logseq DB while focusing on local-first encryption and cross-device sync across desktop and mobile. You define custom object types, relations, and collection views, sync peer-to-peer on a local network for free, and get 100 MB of encrypted cloud relay on the Free tier (paid tiers start around $4/month billed annually).',
					'Two details matter for open-source and Markdown advocates. First, Anytype’s app uses the source-available ASAL license rather than an OSI-approved open-source license, though its underlying any-sync protocol is MIT. Second, notes live in a custom encrypted object store, so external text editors, Git, and local scripts cannot touch your folder directly.',
				],
				figure: {
					src: '/blog/apps/anytype.webp',
					alt: 'Anytype desktop interface showing a gallery set and an open object card with typed properties and tags',
					caption:
						'Anytype displaying a gallery view of a Plant Database set behind an open object page structured with typed relations and tag properties.',
					width: 1878,
					height: 1048,
				},
			},
			{
				id: 'roam-research',
				heading: '7. Roam Research: the original networked block outliner',
				paragraphs: [
					'Roam Research popularized the daily-note outliner, bidirectional links, and sidebar block references that inspired Logseq in the first place. Its keyboard shortcuts and nested block transclusion still feel snappy for researchers and writers who live inside outlines.',
					'For most people evaluating Logseq alternatives in 2026, Roam’s economics and lock-in are hard to justify. It is closed source, cloud-hosted, has no free tier (only a 31-day trial), and costs $15/month or $165/year, with slower core development than newer local-first workspaces. It makes sense mainly for long-time outliner purists who want Roam’s exact habits and accept the annual subscription.',
				],
				figure: {
					src: '/blog/apps/roam-research.webp',
					alt: 'Roam Research interface showing a daily note beside linked pages opened in a multi-pane right sidebar',
					caption:
						'Roam Research (shown with a light community theme) pairing a daily note outliner on the left with linked reference pages open in the right sidebar.',
					width: 1912,
					height: 1044,
				},
			},
			{
				id: 'how-to-choose',
				heading: 'How to pick the right Logseq alternative',
				paragraphs: [
					'Start from the single reason Logseq stopped working for you. Most switches go wrong when people chase a long feature matrix and ignore their main friction point.',
				],
				bullets: [
					'Plain Markdown files as the source of truth, paired with native Rust Tasks, Projects, Calendar, offline transcription, MIT sync, and local Orbs: Noura.',
					'Plain Markdown files with mature iOS and Android apps today and 2,000+ community plugins: Obsidian.',
					'Structured supertags and live outliner queries in a cloud workspace: Tana.',
					'Open-source block editing with built-in flashcards, PDF annotations, and Docker web access: SiYuan.',
					'Free self-hosted hierarchical wiki with note cloning and JavaScript scripting: TriliumNext.',
					'Encrypted local-first typed objects across desktop and mobile: Anytype.',
					'Classic cloud block outliner with Roam’s original conventions: Roam Research.',
				],
			},
		],
		takeaways: [
			'After Logseq’s July 13, 2026 SQLite DB shift, only Noura and Obsidian on this list keep plain editable Markdown files as the canonical store on disk.',
			'Noura ships MIT open-source Rust desktop and sync server code, built-in Tasks, Projects, Calendar, and offline transcription, plus persistent local Orbs guarded by Grants and the Rule of Two.',
			'If structured outliner supertags matter more to you than local Markdown files, Tana (cloud) and Anytype (local encrypted objects) are the closest matches.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Logseq deep dive',
				href: '/blog/noura-vs-logseq/',
			},
			{ label: 'Noura vs. Obsidian', href: '/blog/noura-vs-obsidian/' },
			{
				label: 'SQLite as a disposable cache',
				href: '/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{ label: 'See hosted sync plans', href: '/pricing/' },
		],
		faqs: [
			{
				question:
					'Which Logseq alternatives keep plain Markdown files on disk?',
				answer:
					'Noura and Obsidian both keep plain Markdown files in a local folder as the canonical store. Noura uses a disposable local SQLite cache that rebuilds from disk and ships under the MIT license; Obsidian is closed source with mature mobile apps and a large plugin catalog. SiYuan, TriliumNext, Anytype, Tana, and Roam do not use directly editable plain Markdown files as their primary storage.',
			},
			{
				question: 'Is Logseq OG still safe to use in 2026?',
				answer:
					'Logseq OG still receives security patches and Electron updates in maintenance mode, so existing plain-Markdown graphs keep working for now. However, it receives no new features, and community plugin support is gradually shifting away as Logseq focuses on the SQLite 2.0 DB branch.',
			},
			{
				question:
					'Which Logseq DB alternative is closest to Logseq’s supertags and classes?',
				answer:
					'Tana is the closest match for outliner supertags and structured live queries if you accept cloud hosting and a paid subscription. Anytype is the closest local-first option for custom object types and relations with encrypted sync.',
			},
			{
				question:
					'Which Logseq alternatives are open source and self-hostable?',
				answer:
					'Noura (MIT license for both desktop app and official encrypted sync server), SiYuan (AGPL-3.0, with paid sync connectors or self-hosted Docker web access), and TriliumNext (AGPL-3.0, completely free self-hosted server). Anytype is source-available under ASAL with an MIT sync protocol.',
			},
			{
				question:
					'Can I move my Logseq Markdown folder to Noura without losing data?',
				answer:
					'Yes. Copy your Logseq OG pages and journals folders (or a Markdown export from Logseq DB) into a test folder and open it in Noura. Noura reads standard Markdown directly without importing notes into a database, and unchanged notes stay byte-for-byte identical.',
			},
		],
	},
	fr: {
		slug: 'best-logseq-alternatives',
		title: 'Les 7 meilleures alternatives à Logseq en 2026',
		metaTitle: 'Les 7 meilleures alternatives à Logseq en 2026 | Noura',
		description:
			'Comparatif des 7 meilleures alternatives à Logseq après le virage SQLite de 2026 : Noura, Obsidian, Tana, SiYuan, TriliumNext, Anytype et Roam Research.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '10 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Lorsque Logseq a lancé Logseq 2.0 Beta sur SQLite le 13 juillet 2026 et placé Logseq OG (Markdown) en maintenance uniquement, de nombreux utilisateurs ont commencé à chercher des alternatives à Logseq. Certains veulent retrouver de simples fichiers Markdown sur disque ; d’autres préfèrent des supertags structurés ou un serveur auto-hébergé stable. Voici les sept alternatives à Logseq DB qui valent vraiment l’examen en 2026.',
		heroVisual: {
			src: '/blog/best-logseq-alternatives-fr.webp',
			alt: 'Vue d’ensemble des 7 meilleures alternatives à Logseq en 2026 selon le stockage Markdown, les supertags et l’auto-hébergement',
			caption:
				'Sept alternatives ciblées à Logseq 2.0 DB et Logseq OG, comparées selon le format de fichiers, la licence et la méthode de travail.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-people-leave-logseq-in-2026',
				heading: 'Pourquoi chercher une alternative à Logseq DB en 2026',
				paragraphs: [
					'Logseq garde de vrais points forts : prise de notes rapide par blocs à puces, journaux quotidiens, requêtes Datalog, classes typées en mode DB et licence libre AGPL-3.0. Si vous travaillez en listes imbriquées et acceptez une base SQLite locale comme source unique, Logseq 2.0 peut encore convenir.',
					'La plupart des personnes qui cherchent les meilleures alternatives à Logseq en 2026 rencontrent les mêmes limites depuis la scission du 13 juillet 2026. Mettre l’état canonique dans SQLite casse la synchronisation de fichiers via Syncthing, Git ou iCloud et fait craindre la corruption d’un fichier unique. Markdown Mirror reste un export à sens unique qui écrase les modifications externes et provoque des pics CPU sur les grands graphes. Les anciens modules Markdown ont cessé de fonctionner en mode DB, la rédaction de longs documents reste malaisée dans un planificateur à puces, et Logseq n’intègre ni transcription de réunions hors ligne ni agents IA persistants.',
					'Ces sept outils couvrent les vrais choix selon ce qui vous avait attiré vers Logseq : fichiers Markdown simples, supertags structurés ou auto-hébergement.',
				],
				table: {
					headers: ['Alternative', 'Stockage et licence', 'Meilleur choix pour'],
					rows: [
						[
							'1. Noura',
							'Dossier Markdown simple + cache SQLite jetable ; MIT (bureau et serveur de synchro)',
							'Garder des fichiers Markdown simples avec Tâches, Projets, Calendrier, transcription hors ligne et Orbs en Rust natif',
						],
						[
							'2. Obsidian',
							'Coffre Markdown simple ; code fermé (bureau/mobile gratuits, synchro payante)',
							'Les utilisateurs de Markdown pur qui veulent iOS/Android dès aujourd’hui et plus de 2 000 modules',
						],
						[
							'3. Tana',
							'Base en ligne ; code fermé (offre gratuite limitée, Pro dès ~15–20 $/mois annuel)',
							'Ceux qui veulent les supertags et la vitesse d’un planificateur dans un outil en ligne abouti',
						],
						[
							'4. SiYuan',
							'Fichiers JSON (.sy) locaux + index SQLite ; AGPL-3.0 (connecteurs synchro payants)',
							'Les adeptes de blocs en logiciel libre cherchant bases intégrées, annotations PDF et cartes mémoire',
						],
						[
							'5. TriliumNext',
							'Base SQLite ; AGPL-3.0 (100 % gratuit, aucune offre payante)',
							'L’auto-hébergement gratuit avec arborescence profonde, clonage de notes et scripts',
						],
						[
							'6. Anytype',
							'Graphe d’objets local chiffré E2EE ; source disponible ASAL (any-sync MIT)',
							'Les objets typés locaux chiffrés avec applications mobiles et synchro pair-à-pair',
						],
						[
							'7. Roam Research',
							'Base en ligne ; code fermé (15 $/mois ou 165 $/an, pas d’offre gratuite)',
							'Les puristes du journal quotidien par blocs fidèles au modèle historique de Roam',
						],
					],
				},
				figure: {
					src: '/blog/apps/logseq.webp',
					alt: 'Interface bureau de Logseq montrant le journal quotidien en plan à puces imbriquées et liens entre crochets',
					caption:
						'Vue journal de Logseq avec accès aux tableaux blancs, fiches mémoire et graphe dans la barre latérale, et puces imbriquées reliées par doubles crochets.',
					width: 983,
					height: 847,
				},
			},
			{
				id: 'noura',
				heading: '1. Noura : fichiers Markdown simples, outils natifs et synchro MIT',
				paragraphs: [
					'Noura est le choix le plus direct si vous aviez adopté Logseq pour ses fichiers simples et refusez le basculement SQLite de juillet 2026. Chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et chat IA reste un fichier Markdown ou ordinaire dans un seul dossier sur votre ordinateur. Noura utilise aussi un index SQLite local (index.sqlite) pour la recherche rapide et les vues filtrées, mais cet index demeure strictement un cache jetable hors de vos fichiers canoniques. Supprimez index.sqlite à tout moment : Noura reconstruit exactement le même espace depuis le disque. Les éditions externes via VS Code, Neovim, Git ou Syncthing sont protégées par contrôles de révision BLAKE3, et les notes inchangées restent identiques octet pour octet.',
					'Écrit nativement en Rust avec egui pour macOS, Windows et Linux, Noura démarre vite, consomme peu de mémoire vive et garde une interface plus calme qu’un graphe saturé de requêtes. Son noyau Rust couvre les fichiers, la recherche et un éditeur Markdown visuel pour de vrais documents, tandis que huit extensions WebAssembly officielles s’activent dossier par dossier : Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes), Projets (Tableau, Liste, Fichiers), Calendrier (vues mois, semaine et jour avec tâches datées), Graphe, Dictée et Transcription de réunions locales sur l’appareil, Chat et Orbs.',
					'Le client de bureau comme le serveur officiel de synchronisation chiffrée de bout en bout sont libres sous licence MIT. L’usage hors ligne reste gratuit sans compte. La synchronisation hébergée chiffrée démarre avec un forfait Gratuit (100 Mo, 1 espace, jusqu’à 4 membres), Standard à 4 $/mois facturé annuellement (5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus à 8 $/mois facturé annuellement (10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres), ou vous auto-hébergez le serveur MIT sur SQLite ou PostgreSQL pour 0 $. Les compromis à connaître : Noura privilégie les documents plutôt qu’un planificateur strict avec requêtes Datalog, et les applications mobiles suivent encore sur la feuille de route pendant que macOS, Windows et Linux sont disponibles aujourd’hui.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'L’application de bureau Noura affichant un dossier Markdown ordinaire à côté d’une note ouverte',
					caption:
						'Noura conserve chaque note, tâche, projet, entrée de calendrier et transcription en fichiers Markdown ordinaires dans un seul dossier à vous.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'noura-orbs',
				heading: 'Les agents persistants intégrés dans Noura (Orbs)',
				paragraphs: [
					'Un autre décalage avec Logseq tient à l’évolution de l’IA en 2026. On est passé du simple panneau de chat ponctuel aux agents persistants qui s’exécutent sur horaire ou événement et gardent une mémoire sur la durée. En local, OpenClaw a popularisé cet usage sur sa propre machine ; dans le nuage, Claude Duet, Grok Bot, Meta Muse et Manus font tourner ces agents sur des machines virtuelles hébergées. Dépendre d’une VM distante comporte un risque réel : lors de son intégration et de son arrêt chez Meta en 2026, Manus a dû supprimer des mois de données utilisateurs.',
					'Noura intègre ces agents persistants directement dans votre dossier sous forme d’Orbs. Chaque Orb lit ses consignes en Markdown ordinaire et écrit sa mémoire persistante en Markdown à côté de vos notes, avec déclenchement manuel, planifié ou sur événement comme la fin d’une transcription de réunion. Le texte d’un prompt ne bloque jamais une injection : le noyau Rust applique donc des Grants ciblés et la règle des deux, mettant en pause tout appel sortant risqué dès que des fichiers privés croisent une source externe non fiable. Les Orbs fonctionnent avec vos propres clés API (BYOK), ChatGPT Plus ou Pro, ou Ollama en local.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface du chat IA et des Orbs de Noura travaillant directement sur les fichiers Markdown locaux',
					caption:
						'Les Orbs de Noura gardent consignes et mémoire persistante en Markdown dans votre dossier, encadrés par les Grants et la règle des deux.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'obsidian',
				heading: '2. Obsidian : coffre Markdown simple et plus de 2 000 modules',
				paragraphs: [
					'Obsidian reste le voisin le plus proche de Logseq OG pour quiconque exige des fichiers Markdown ordinaires sur disque. Ouvrir votre dossier Markdown de Logseq OG dans Obsidian demande peu d’ajustements, et des applications éprouvées tournent déjà sur macOS, Windows, Linux, iOS et Android. Des modules communautaires comme Outliner, Dataview et Tasks permettent de retrouver une bonne part des habitudes de journal quotidien.',
					'Le revers touche la maintenance et la licence. Obsidian est un logiciel Electron à code fermé sans serveur de synchronisation officiel auto-hébergeable ; Obsidian Sync ne propose aucune offre gratuite (4 $/mois annuel pour Standard, 8 $/mois annuel pour Plus). Gérer tâches, calendrier, transcription ou agents demande d’installer et de maintenir plusieurs modules tiers, souvent avec une syntaxe à émojis dans les notes. Si des applications iOS et Android mûres sur fichiers Markdown priment aujourd’hui, Obsidian reste difficile à battre ; si vous voulez une licence MIT, une synchronisation gratuite ou auto-hébergée et des outils natifs prêts à l’emploi, mieux vaut regarder ailleurs.',
				],
				figure: {
					src: '/blog/apps/obsidian.webp',
					alt: 'Interface bureau d’Obsidian en mode sombre avec explorateur de fichiers, note Markdown, graphe et mentions liées',
					caption:
						'Obsidian en mode sombre avec les fichiers et étiquettes à gauche, une note Markdown face à la vue graphe, puis le plan et les rétro-liens à droite.',
					width: 1920,
					height: 1018,
				},
			},
			{
				id: 'tana',
				heading: '3. Tana : planificateur structuré et supertags dans le nuage',
				paragraphs: [
					'Si vous attendiez surtout de Logseq 2.0 DB les classes typées, l’héritage de propriétés et les requêtes sur blocs, Tana offre la transition la plus directe. Chaque puce dans Tana peut porter des supertags dotés de champs typés, des vues de recherche dynamiques et une capture de réunions intégrée sans subir de migrations bêta.',
					'Tana assume le compromis inverse des outils locaux. Le logiciel est fermé, hébergé dans le nuage et ne stocke pas un dossier Markdown éditable sur votre disque. Après une offre gratuite plafonnée, les abonnements Pro tournent autour de 15 à 20 $/mois facturés annuellement, et 30 $/utilisateur/mois et plus en formule Business. C’est le choix logique si les supertags et la rapidité d’un planificateur pèsent plus pour vous que la maîtrise locale des fichiers.',
				],
				figure: {
					src: '/blog/apps/tana.webp',
					alt: 'Interface bureau de Tana montrant un document structuré en plan avec surlignages et panneau de commentaires',
					caption:
						'Tana affichant un plan structuré à champs et éléments surlignés à côté d’un panneau latéral de discussions.',
					width: 1920,
					height: 1016,
				},
			},
			{
				id: 'siyuan',
				heading: '4. SiYuan : base de connaissances par blocs libre et auto-hébergeable',
				paragraphs: [
					'SiYuan est un outil de gestion des connaissances local sous licence AGPL-3.0 centré sur les références de blocs, la transclusion et les attributs structurés. Pour les utilisateurs de Logseq qui souhaitent des bases de données intégrées, l’annotation PDF, des cartes mémoire à répétition espacée et une interface web auto-hébergée via Docker avec clients bureau et mobile, SiYuan couvre de nombreux usages de recherche.',
					'Vérifiez toutefois son stockage avant de migrer. SiYuan enregistre chaque document en JSON (.sy) avec un index SQLite : impossible donc d’éditer vos notes en Markdown direct dans VS Code, Neovim ou Git. Il déconseille aussi la synchronisation par Syncthing ou Dropbox pour éviter la corruption, et réserve la synchronisation officielle S3/WebDAV ou SiYuan Cloud à des licences ou forfaits payants.',
				],
				figure: {
					src: '/blog/apps/siyuan.webp',
					alt: 'Interfaces bureau et mobile de SiYuan montrant onglets, plan, éditeur par blocs, graphe et rétro-liens',
					caption:
						'SiYuan avec onglets de documents, arborescence et plan à gauche, éditeur par blocs au centre, graphe et rétro-liens à droite, ainsi que la vue mobile sombre.',
					width: 1920,
					height: 1116,
				},
			},
			{
				id: 'triliumnext',
				heading: '5. TriliumNext : arborescence libre et clonage de notes',
				paragraphs: [
					'Après l’archivage du projet Trilium Notes par son auteur initial, la communauté a repris le flambeau avec TriliumNext sous licence AGPL-3.0. TriliumNext gère sans peine de très grandes bases personnelles en arborescence profonde, avec clonage d’une même note dans plusieurs branches, scripts JavaScript intégrés et serveur web auto-hébergé 100 % gratuit sans offre payante.',
					'Comme TriliumNext place toutes les notes dans une seule base SQLite, il ne répond pas à ceux qui quittent Logseq pour retrouver un dossier de fichiers Markdown. Son interface reste très utilitaire et privilégie l’arbre hiérarchique plutôt que le flux du journal quotidien.',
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
				id: 'anytype',
				heading: '6. Anytype : graphe d’objets local chiffré de bout en bout',
				paragraphs: [
					'Anytype rejoint l’ambition d’objets typés de Logseq DB tout en misant sur le chiffrement local et la synchronisation multi-appareils sur bureau et mobile. Vous créez des types d’objets, des relations et des vues filtrées, synchronisez gratuitement en pair-à-pair sur réseau local et profitez de 100 Mo gratuits en relais chiffré (forfaits payants dès environ 4 $/mois facturés annuellement).',
					'Deux points comptent pour les amateurs de Markdown et de logiciel libre. D’abord, l’application emploie la licence source disponible ASAL plutôt qu’une licence libre reconnue par l’OSI (même si son protocole any-sync est sous licence MIT). Ensuite, les notes résident dans un magasin d’objets chiffré spécifique, si bien que ni un éditeur externe ni Git ne peuvent lire ou modifier le dossier directement.',
				],
				figure: {
					src: '/blog/apps/anytype.webp',
					alt: 'Interface bureau d’Anytype montrant une galerie et une fiche d’objet ouverte avec propriétés typées et étiquettes',
					caption:
						'Anytype affichant une vue galerie derrière une fiche d’objet structurée avec des relations typées et des étiquettes.',
					width: 1878,
					height: 1048,
				},
			},
			{
				id: 'roam-research',
				heading: '7. Roam Research : le pionnier des blocs reliés en ligne',
				paragraphs: [
					'Roam Research a popularisé le journal quotidien à puces, les liens bidirectionnels et les références de blocs en barre latérale qui ont inspiré Logseq. Ses raccourcis clavier et la transclusion de blocs gardent un rythme efficace pour les chercheurs habitués à ce modèle.',
					'En 2026, le tarif et la fermeture de Roam pèsent lourd face aux autres alternatives à Logseq. Le service est propriétaire, hébergé dans le nuage, sans offre gratuite (essai de 31 jours seulement) à 15 $/mois ou 165 $/an, avec un rythme d’évolution lent comparé aux espaces locaux récents. Il ne se justifie guère que pour les adeptes de longue date attachés aux habitudes exactes de Roam.',
				],
				figure: {
					src: '/blog/apps/roam-research.webp',
					alt: 'Interface Roam Research montrant une note quotidienne à côté de pages liées ouvertes dans la barre latérale droite',
					caption:
						'Roam Research (présenté avec un thème clair communautaire) associant une note quotidienne à gauche et plusieurs pages liées ouvertes dans la barre latérale.',
					width: 1912,
					height: 1044,
				},
			},
			{
				id: 'how-to-choose',
				heading: 'Comment choisir la bonne alternative à Logseq',
				paragraphs: [
					'Partez de la raison principale pour laquelle Logseq ne vous convient plus. On perd souvent du temps en comparant des grilles interminables sans corriger le blocage réel.',
				],
				bullets: [
					'Fichiers Markdown canoniques avec Tâches, Projets, Calendrier, transcription hors ligne, synchro MIT et Orbs locaux : Noura.',
					'Fichiers Markdown avec applications iOS/Android mûres dès aujourd’hui et plus de 2 000 modules : Obsidian.',
					'Supertags structurés et requêtes dynamiques par blocs dans le nuage : Tana.',
					'Éditeur de blocs libre avec cartes mémoire, annotations PDF et accès web Docker : SiYuan.',
					'Wiki hiérarchique auto-hébergé 100 % gratuit avec clonage et scripts : TriliumNext.',
					'Objets typés locaux chiffrés sur bureau et mobile : Anytype.',
					'Planificateur en ligne historique fidèle au modèle d’origine : Roam Research.',
				],
			},
		],
		takeaways: [
			'Après le passage de Logseq à SQLite le 13 juillet 2026, seuls Noura et Obsidian dans cette sélection gardent des fichiers Markdown ordinaires comme source canonique sur disque.',
			'Noura publie sous licence MIT son client Rust et son serveur de synchro, intègre Tâches, Projets, Calendrier et transcription hors ligne, et ajoute des Orbs persistants encadrés par Grants et la règle des deux.',
			'Si les supertags et blocs typés comptent plus pour vous que des fichiers Markdown locaux, Tana (en ligne) et Anytype (objets locaux chiffrés) sont les options les plus proches.',
		],
		relatedLinks: [
			{
				label: 'Comparatif complet Noura vs Logseq',
				href: '/fr/blog/noura-vs-logseq/',
			},
			{ label: 'Noura vs Obsidian', href: '/fr/blog/noura-vs-obsidian/' },
			{
				label: 'SQLite comme cache jetable',
				href: '/fr/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{ label: 'Voir les tarifs de synchro', href: '/fr/pricing/' },
		],
		faqs: [
			{
				question:
					'Quelles alternatives à Logseq gardent de vrais fichiers Markdown sur disque ?',
				answer:
					'Noura et Obsidian conservent tous deux des fichiers Markdown ordinaires dans un dossier local comme source canonique. Noura utilise un cache SQLite local jetable qui se reconstruit depuis le disque et est libre sous licence MIT ; Obsidian est propriétaire avec des applications mobiles mûres et un vaste catalogue de modules. SiYuan, TriliumNext, Anytype, Tana et Roam n’utilisent pas le Markdown éditable en direct comme stockage principal.',
			},
			{
				question: 'Peut-on encore utiliser Logseq OG sans risque en 2026 ?',
				answer:
					'Logseq OG reçoit encore des correctifs de sécurité et des mises à jour Electron en mode maintenance : vos graphes Markdown actuels continuent donc de fonctionner. En revanche, aucune nouvelle fonction n’y arrive et les auteurs de modules migrent peu à peu vers la branche SQLite 2.0 DB.',
			},
			{
				question:
					'Quelle alternative à Logseq DB ressemble le plus aux supertags et classes ?',
				answer:
					'Tana est l’équivalent le plus proche pour les supertags et les requêtes structurées si vous acceptez l’hébergement en ligne et un abonnement payant. Anytype est l’option locale la plus proche pour définir des types d’objets et des relations avec synchronisation chiffrée.',
			},
			{
				question:
					'Quelles alternatives à Logseq sont libres et auto-hébergeables ?',
				answer:
					'Noura (licence MIT pour l’application de bureau et le serveur officiel chiffré), SiYuan (AGPL-3.0, avec connecteurs de synchro payants ou accès web Docker) et TriliumNext (AGPL-3.0, serveur auto-hébergé entièrement gratuit). Anytype est sous licence source disponible ASAL avec un protocole de synchro MIT.',
			},
			{
				question:
					'Puis-je transférer mon dossier Markdown Logseq vers Noura sans perte ?',
				answer:
					'Oui. Copiez vos dossiers pages et journals de Logseq OG (ou un export Markdown de Logseq DB) dans un dossier de test puis ouvrez-le dans Noura. Noura lit le Markdown standard directement sans import dans une base de données et laisse les fichiers inchangés identiques octet pour octet.',
			},
		],
	},
	es: {
		slug: 'best-logseq-alternatives',
		title: 'Las 7 mejores alternativas a Logseq en 2026',
		metaTitle: '7 mejores alternativas a Logseq en 2026 | Noura',
		description:
			'Compara las 7 mejores alternativas a Logseq tras el salto a SQLite en 2026: Noura, Obsidian, Tana, SiYuan, TriliumNext, Anytype y Roam Research.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '10 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Cuando Logseq lanzó Logseq 2.0 Beta respaldado por SQLite el 13 de julio de 2026 y pasó la versión en Markdown plano (Logseq OG) a modo de mantenimiento, miles de personas empezaron a buscar alternativas. Unas quieren recuperar sus notas en archivos Markdown normales; otras buscan superetiquetas tipadas o servidores autoalojados sin fallos eternos de beta. Estas siete alternativas a Logseq DB cubren los caminos reales que conviene evaluar en 2026.',
		heroVisual: {
			src: '/blog/best-logseq-alternatives-es.webp',
			alt: 'Resumen visual de las 7 mejores alternativas a Logseq en 2026 para archivos Markdown, superetiquetas y autoalojamiento',
			caption:
				'Siete alternativas concretas a Logseq 2.0 DB y Logseq OG, agrupadas por formato de archivo, licencia abierta y forma de trabajo.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-people-leave-logseq-in-2026',
				heading:
					'Por qué tantos buscan alternativas a Logseq DB en 2026',
				paragraphs: [
					'Logseq todavía merece reconocimiento por lo que hace bien: esquemas rápidos por bloques, diarios, consultas Datalog, clases tipadas en modo DB y código abierto AGPL-3.0. Si te resulta cómodo escribir en viñetas anidadas y mantener todo dentro de un único grafo SQLite, Logseq 2.0 puede funcionar.',
					'La mayoría de quienes buscan hoy alternativas a Logseq chocan con los mismos problemas prácticos tras la división del 13 de julio de 2026. Mover el estado principal a SQLite rompió la sincronización de archivos con Syncthing, Git e iCloud, despertando el miedo lógico a corromper un único archivo binario. Markdown Mirror exporta en un solo sentido, sobrescribe ediciones externas y dispara el uso de CPU en grafos grandes. Los plugins antiguos de Markdown dejaron de funcionar durante la reescritura, escribir documentos largos en viñetas sigue siendo incómodo y Logseq carece de transcripción de reuniones sin conexión y de agentes de IA persistentes.',
					'Estas siete herramientas cubren las opciones reales según lo que te atrajo de Logseq: archivos Markdown simples, superetiquetas estructuradas o autoalojamiento.',
				],
				table: {
					headers: [
						'Alternativa',
						'Almacenamiento y licencia',
						'Mejor encaje',
					],
					rows: [
						[
							'1. Noura',
							'Carpeta Markdown simple + caché SQLite desechable; MIT (escritorio y servidor)',
							'Propiedad real en Markdown con Tareas, Proyectos, Calendario, transcripción sin conexión y Orbs en Rust nativo',
						],
						[
							'2. Obsidian',
							'Bóveda Markdown simple; código cerrado (escritorio/móvil gratis, sincronización de pago)',
							'Usuarios de Markdown puro que necesitan iOS/Android hoy y más de 2000 plugins comunitarios',
						],
						[
							'3. Tana',
							'Base en la nube; código cerrado (plan gratuito, Pro desde ~$15–$20/mes anual)',
							'Usuarios avanzados que quieren las superetiquetas de Logseq DB y velocidad de esquemas en una app web pulida',
						],
						[
							'4. SiYuan',
							'Archivos locales JSON (.sy) + índice SQLite; AGPL-3.0 (conectores de sincronización de pago)',
							'Quienes buscan esquemas por bloques abiertos con bases integradas, anotación de PDF y tarjetas de estudio',
						],
						[
							'5. TriliumNext',
							'Base SQLite; AGPL-3.0 (100 % gratuito, sin planes de pago)',
							'Autoalojamiento con árboles jerárquicos profundos, clonación de notas y scripts',
						],
						[
							'6. Anytype',
							'Almacén local de objetos con E2EE; código visible ASAL (any-sync MIT)',
							'Usuarios enfocados en privacidad que quieren objetos tipados, apps móviles y sincronización P2P cifrada',
						],
						[
							'7. Roam Research',
							'Base en la nube; código cerrado ($15/mes o $165/año, sin plan gratuito)',
							'Puristas veteranos del esquema por bloques fieles al modelo original de diarios de Roam',
						],
					],
				},
				figure: {
					src: '/blog/apps/logseq.webp',
					alt: 'Interfaz de escritorio de Logseq mostrando el diario con esquema de viñetas anidadas y enlaces entre páginas',
					caption:
						'Vista de diario de Logseq con accesos laterales a pizarras, tarjetas y grafo, más viñetas anidadas conectadas por dobles corchetes.',
					width: 983,
					height: 847,
				},
			},
			{
				id: 'noura',
				heading:
					'1. Noura: archivos Markdown simples, flujos nativos y sincronización MIT',
				paragraphs: [
					'Noura es la coincidencia más clara si elegiste Logseq por la promesa de archivos planos y rechazaste el giro a SQLite de julio de 2026. Cada nota, tarea, ficha de proyecto, evento de calendario, transcripción de reunión y chat de IA vive como un archivo Markdown o archivo normal dentro de una carpeta en tu disco. Noura mantiene un índice SQLite local (index.sqlite) para búsquedas y vistas rápidas, pero estrictamente como caché desechable fuera de tu estado real. Borra index.sqlite cuando quieras y Noura reconstruye exactamente el mismo espacio desde el disco. Las ediciones externas en VS Code, Neovim, Git o Syncthing quedan protegidas por comprobaciones de revisión BLAKE3, y las notas sin cambios permanecen idénticas byte por byte.',
					'Escrita de forma nativa en Rust y egui para macOS, Windows y Linux, Noura arranca más rápido y consume menos memoria que las apps Electron, con una interfaz más serena que un esquema cargado de consultas. Su núcleo en Rust se ocupa de archivos, búsqueda y un editor Markdown visual para documentos completos, mientras ocho plugins WebAssembly oficiales se activan por carpeta: Tareas (Hoy, Próximos 7 días, Todas, Mis listas), Proyectos (Tablero, Lista, Archivos), Calendario (mes, semana y día con tareas fechadas), Grafo, Dictado y Transcripción de reuniones locales en el dispositivo, Chat y Orbs.',
					'Tanto el cliente de escritorio como el servidor oficial de sincronización cifrada de extremo a extremo son de código abierto bajo licencia MIT. El uso de escritorio sin conexión es gratuito para siempre y sin cuenta. La sincronización E2EE alojada ofrece Gratis (100 MB, 1 espacio, hasta 4 miembros), Standard a $4/mes anual ($5 mensual, 1 GB, hasta 20 miembros) y Plus a $8/mes anual ($10 mensual, 10 GB, 10 espacios, hasta 20 miembros), o puedes autoalojar el servidor MIT en SQLite o PostgreSQL por $0. Las concesiones hoy: Noura prioriza documentos completos frente a un esquema estricto de bloques con Datalog, y las apps móviles siguen en la hoja de ruta mientras macOS, Windows y Linux ya están disponibles.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Aplicación de escritorio de Noura mostrando una carpeta Markdown simple junto a una nota abierta',
					caption:
						'Noura guarda cada nota, tarea, proyecto, elemento de calendario y transcripción como archivos Markdown normales dentro de una carpeta tuya.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'noura-orbs',
				heading: 'Agentes persistentes integrados en Noura (Orbs)',
				paragraphs: [
					'Otra razón por la que Logseq se siente atascado en una etapa anterior es cómo cambió la IA en 2026. Los usuarios dejaron atrás los chats aislados de un solo turno para usar agentes persistentes que corren por horario o disparadores y conservan memoria durante semanas. Herramientas como OpenClaw validaron ese modelo en local, mientras plataformas de máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus llevaron esos agentes a servidores de terceros. Depender de una máquina virtual ajena trae riesgos concretos: Manus tuvo que borrar meses de datos de usuarios durante su cierre en Meta en 2026.',
					'Noura integra agentes persistentes directo en tu carpeta en forma de Orbs. Cada Orb corre a partir de instrucciones en Markdown simple y guarda memoria persistente en Markdown junto a tus notas, activándose por horario, bajo demanda o ante eventos como el fin de una transcripción de reunión. Como redactar instrucciones nunca detiene una inyección de prompts, el núcleo en Rust impone Grants acotados y seguimiento de contaminación con la Regla de Dos, pausando llamadas salientes riesgosas cuando se mezclan archivos privados con entradas externas no confiables. Los Orbs funcionan con claves API BYOK, ChatGPT Plus o Pro, u Ollama en local.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat IA y Orbs de Noura trabajando directamente sobre archivos Markdown locales del espacio de trabajo',
					caption:
						'Los Orbs de Noura guardan instrucciones y memoria persistente en Markdown simple dentro de tu carpeta, protegidos por Grants acotados y la Regla de Dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'obsidian',
				heading:
					'2. Obsidian: bóveda Markdown simple con más de 2000 plugins comunitarios',
				paragraphs: [
					'Obsidian ha sido desde hace años el vecino más cercano de Logseq OG para quienes exigen archivos Markdown simples en una carpeta local. Abrir tu directorio Markdown de Logseq OG en Obsidian funciona con mínimos ajustes, y ya ofrece apps maduras en macOS, Windows, Linux, iOS y Android. Plugins comunitarios como Outliner, Dataview y Tasks permiten recrear buena parte de un flujo de diarios al estilo Logseq.',
					'La pega está en el mantenimiento y la licencia. Obsidian es una app Electron de código cerrado sin servidor oficial autoalojable; Obsidian Sync no tiene plan gratuito ($4/mes anual en Standard, $8/mes anual en Plus). Llevar tareas, calendarios, transcripción de reuniones o agentes persistentes exige instalar y cuidar varios plugins comunitarios, a menudo con emojis en línea para fechas y prioridades. Si tener apps de iOS y Android sobre archivos Markdown simples hoy es tu prioridad número uno, Obsidian es difícil de igualar; si prefieres código abierto MIT, sincronización gratuita o autoalojada y flujos nativos de serie, busca otras opciones.',
				],
				figure: {
					src: '/blog/apps/obsidian.webp',
					alt: 'Interfaz de escritorio de Obsidian en modo oscuro con árbol de archivos, nota Markdown, vista de grafo y menciones enlazadas',
					caption:
						'Obsidian en modo oscuro con la barra lateral de archivos y etiquetas, una nota Markdown abierta junto a la vista de grafo y paneles de esquema y enlaces inversos a la derecha.',
					width: 1920,
					height: 1018,
				},
			},
			{
				id: 'tana',
				heading: '3. Tana: editor estructurado de esquemas y superetiquetas en la nube',
				paragraphs: [
					'Si seguías Logseq 2.0 DB por sus clases tipadas, herencia de propiedades y consultas estructuradas en esquemas, Tana es la alternativa más fiel. Cada viñeta en Tana puede llevar superetiquetas (esquemas reutilizables con campos tipados), vistas de búsqueda en vivo y captura de reuniones integrada sin sufrir migraciones de bases en beta.',
					'Tana hace la apuesta opuesta a las apps Markdown locales. Es código cerrado, vive en la nube y no mantiene una carpeta editable de archivos Markdown en tu disco. Arranca con un plan gratuito limitado, sube a unos $15 a $20/mes con facturación anual en Pro y supera los $30/usuario/mes en equipos Business. Elígelo cuando las superetiquetas y la velocidad de esquema importen más que la propiedad local de archivos.',
				],
				figure: {
					src: '/blog/apps/tana.webp',
					alt: 'Interfaz de escritorio de Tana mostrando un documento estructurado en esquema con resaltados en línea y un panel derecho de comentarios',
					caption:
						'Tana mostrando un documento estructurado con viñetas de campos y resaltados en línea junto a un panel de hilos de discusión del equipo.',
					width: 1920,
					height: 1016,
				},
			},
			{
				id: 'siyuan',
				heading:
					'4. SiYuan: base de conocimiento por bloques abierta y autoalojable',
				paragraphs: [
					'SiYuan es una herramienta PKM local primero bajo AGPL-3.0 centrada en referencias por bloque, transclusión y atributos estructurados. Para usuarios de Logseq que quieren bases de datos integradas, subrayado de PDF, tarjetas de repetición espaciada y una interfaz web autoalojada en Docker junto con apps de escritorio y móvil, SiYuan abarca muchos hábitos de investigación.',
					'Revisa el almacenamiento antes de migrar. SiYuan guarda los documentos como archivos JSON con extensión .sy respaldados por SQLite local, así que no puedes editar notas como Markdown simple en VS Code, Neovim o Git. También advierte contra sincronizar su carpeta con Syncthing o Dropbox para evitar corrupción, y desbloquea la sincronización oficial S3/WebDAV o SiYuan Cloud con pagos únicos o planes en la nube.',
				],
				figure: {
					src: '/blog/apps/siyuan.webp',
					alt: 'Interfaces de escritorio y móvil de SiYuan mostrando documentos en pestañas, esquema, editor de bloques, vista de grafo y enlaces inversos',
					caption:
						'SiYuan con documentos en pestañas, árbol y esquema a la izquierda, editor de bloques al centro, grafo y enlaces inversos a la derecha y vista móvil oscura.',
					width: 1920,
					height: 1116,
				},
			},
			{
				id: 'triliumnext',
				heading:
					'5. TriliumNext: árbol jerárquico abierto con clonación de notas',
				paragraphs: [
					'Cuando el creador original de Trilium Notes archivó el proyecto, la comunidad lo continuó como TriliumNext bajo licencia AGPL-3.0. Maneja bases de conocimiento personales muy grandes organizadas en árboles profundos, con clonación de notas (colocar la misma nota bajo varias ramas padre), scripts propios en JavaScript, fórmulas y diagramas, y un servidor web autoalojado integrado por $0 sin planes de pago.',
					'Como TriliumNext guarda cada nota dentro de una sola base SQLite, no sirve a quienes dejan Logseq para volver a carpetas Markdown simples. Su interfaz prioriza la utilidad técnica densa sobre la lectura serena, y gira en torno a árboles más que a diarios.',
				],
				figure: {
					src: '/blog/apps/trilium.webp',
					alt: 'Interfaz de escritorio de TriliumNext con el árbol jerárquico de notas, editor de texto enriquecido, tabla de contenidos y vista móvil',
					caption:
						'Interfaz de escritorio de TriliumNext con el árbol plegable de notas, editor de texto enriquecido, tabla de contenidos a la derecha y vista web móvil.',
					width: 1920,
					height: 1315,
				},
			},
			{
				id: 'anytype',
				heading: '6. Anytype: grafo local de objetos cifrado',
				paragraphs: [
					'Anytype comparte la ambición de objetos tipados de Logseq DB enfocándose en cifrado local primero y sincronización entre escritorio y móvil. Defines tipos de objeto, relaciones y vistas de colecciones, sincronizas gratis punto a punto en tu red local y cuentas con 100 MB de respaldo cifrado en la nube en el plan Gratis (los planes de pago parten alrededor de $4/mes anual).',
					'Dos puntos importan para defensores del código abierto y Markdown. Primero, la app de Anytype usa la licencia de código visible ASAL y no una licencia OSI abierta, aunque su protocolo any-sync es MIT. Segundo, las notas viven en un almacén cifrado propio, así que editores externos, Git y scripts locales no pueden tocar tu carpeta directamente.',
				],
				figure: {
					src: '/blog/apps/anytype.webp',
					alt: 'Interfaz de escritorio de Anytype mostrando un conjunto en galería y una tarjeta de objeto abierta con propiedades tipadas y etiquetas',
					caption:
						'Anytype mostrando una vista galería de un conjunto de plantas detrás de una página de objeto estructurada con relaciones tipadas y etiquetas.',
					width: 1878,
					height: 1048,
				},
			},
			{
				id: 'roam-research',
				heading:
					'7. Roam Research: el editor de esquemas en red original',
				paragraphs: [
					'Roam Research popularizó el esquema de diarios, los enlaces bidireccionales y las referencias de bloques en barra lateral que inspiraron a Logseq desde el inicio. Sus atajos de teclado y la transclusión anidada de bloques siguen resultando ágiles para investigadores y escritores que viven en listas.',
					'Para la mayoría de quienes evalúan alternativas a Logseq en 2026, el precio y el encierro de Roam resultan difíciles de justificar. Es código cerrado, vive en la nube, no tiene plan gratuito (solo prueba de 31 días) y cuesta $15/mes o $165/año, con un ritmo de desarrollo más lento que los espacios locales recientes. Tiene sentido sobre todo para puristas que quieren exactamente los hábitos de Roam y aceptan la cuota anual.',
				],
				figure: {
					src: '/blog/apps/roam-research.webp',
					alt: 'Interfaz de Roam Research mostrando una nota diaria junto a páginas enlazadas abiertas en una barra lateral derecha con varios paneles',
					caption:
						'Roam Research (con tema claro comunitario) combinando un diario en esquema a la izquierda con páginas de referencia enlazadas abiertas en la barra lateral derecha.',
					width: 1912,
					height: 1044,
				},
			},
			{
				id: 'how-to-choose',
				heading: 'Cómo elegir la alternativa adecuada a Logseq',
				paragraphs: [
					'Parte del motivo concreto por el que Logseq dejó de encajar contigo. La mayoría de las migraciones fallan cuando alguien persigue una matriz larga de funciones y olvida su fricción principal.',
				],
				bullets: [
					'Archivos Markdown simples como fuente de verdad, junto con Tareas, Proyectos, Calendario, transcripción sin conexión, sincronización MIT y Orbs locales en Rust nativo: Noura.',
					'Archivos Markdown simples con apps maduras de iOS y Android hoy y más de 2000 plugins comunitarios: Obsidian.',
					'Superetiquetas estructuradas y consultas en vivo de esquemas en la nube: Tana.',
					'Edición por bloques de código abierto con tarjetas integradas, anotación de PDF y acceso web Docker: SiYuan.',
					'Wiki jerárquica autoalojada gratuita con clonación de notas y scripts JavaScript: TriliumNext.',
					'Objetos tipados locales cifrados en escritorio y móvil: Anytype.',
					'Esquema clásico por bloques en la nube con las convenciones originales de Roam: Roam Research.',
				],
			},
		],
		takeaways: [
			'Tras el giro a SQLite de Logseq el 13 de julio de 2026, solo Noura y Obsidian en esta lista conservan archivos Markdown editables simples como almacenamiento principal en disco.',
			'Noura ofrece código abierto MIT en escritorio Rust y servidor de sincronización, Tareas, Proyectos, Calendario y transcripción sin conexión integrados, además de Orbs locales protegidos por Grants y la Regla de Dos.',
			'Si las superetiquetas estructuradas te importan más que los archivos Markdown locales, Tana (nube) y Anytype (objetos cifrados locales) son las coincidencias más cercanas.',
		],
		relatedLinks: [
			{
				label: 'Comparativa a fondo: Noura vs. Logseq',
				href: '/es/blog/noura-vs-logseq/',
			},
			{ label: 'Noura vs. Obsidian', href: '/es/blog/noura-vs-obsidian/' },
			{
				label: 'SQLite como caché desechable',
				href: '/es/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Ver planes de sincronización alojada',
				href: '/es/pricing/',
			},
		],
		faqs: [
			{
				question:
					'¿Qué alternativas a Logseq guardan archivos Markdown simples en disco?',
				answer:
					'Noura y Obsidian conservan archivos Markdown simples en una carpeta local como almacén principal. Noura usa una caché SQLite local desechable que se reconstruye desde el disco y sale bajo licencia MIT; Obsidian es código cerrado con apps móviles maduras y un gran catálogo de plugins. SiYuan, TriliumNext, Anytype, Tana y Roam no usan archivos Markdown editables directos como almacenamiento principal.',
			},
			{
				question: '¿Sigue siendo seguro usar Logseq OG en 2026?',
				answer:
					'Logseq OG todavía recibe parches de seguridad y actualizaciones de Electron en modo de mantenimiento, así que tus grafos Markdown actuales siguen funcionando por ahora. Sin embargo, ya no recibe funciones nuevas y los plugins comunitarios están migrando poco a poco hacia la rama SQLite 2.0 DB.',
			},
			{
				question:
					'¿Qué alternativa a Logseq DB se parece más a sus superetiquetas y clases?',
				answer:
					'Tana es la opción más cercana para superetiquetas en esquemas y consultas estructuradas en vivo si aceptas alojamiento en la nube y suscripción de pago. Anytype es la alternativa local primero más próxima para tipos de objetos y relaciones personalizadas con sincronización cifrada.',
			},
			{
				question:
					'¿Qué alternativas a Logseq son de código abierto y autoalojables?',
				answer:
					'Noura (licencia MIT tanto para la app de escritorio como para el servidor oficial cifrado), SiYuan (AGPL-3.0, con conectores de sincronización de pago o acceso web Docker) y TriliumNext (AGPL-3.0, servidor autoalojado completamente gratuito). Anytype usa la licencia de código visible ASAL con protocolo de sincronización MIT.',
			},
			{
				question:
					'¿Puedo mover mi carpeta Markdown de Logseq a Noura sin perder datos?',
				answer:
					'Sí. Copia tus carpetas pages y journals de Logseq OG (o una exportación Markdown de Logseq DB) a una carpeta de prueba y ábrela en Noura. Noura lee Markdown estándar directamente sin importar las notas a una base de datos y deja los archivos sin cambios idénticos byte por byte.',
			},
		],
	},
};
