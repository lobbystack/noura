import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'best-joplin-alternatives',
		title: '7 Best Joplin Alternatives in 2026',
		metaTitle: '7 Best Joplin Alternatives in 2026 | Noura',
		description:
			'Compare the 7 best Joplin alternatives in 2026 for plain Markdown folders, E2EE sync, native tasks, and built-in AI agents without opaque UUID sync files.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '10 min read',
		author: 'Noura Team',
		lead: 'Joplin earned a loyal following by giving people open-source Markdown notes with free end-to-end encrypted sync over Dropbox, OneDrive, WebDAV, and Nextcloud. People who look for Joplin alternatives in 2026 usually hit the same four walls: notes trapped inside local SQLite and UUID-named sync files, an aging Electron interface, basic checkbox to-dos, and desktop-only AI plugins. Here are seven practical replacements and where each one fits.',
		heroVisual: {
			src: '/blog/best-joplin-alternatives-en.webp',
			alt: 'Comparison card for the 7 best Joplin alternatives in 2026 featuring Noura, Obsidian, Notesnook, Standard Notes, TriliumNext, Logseq, and Anytype',
			caption:
				'Seven open-source and local-first Joplin alternatives compared on storage format, end-to-end encryption, tasks, and AI workflows.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-people-leave-joplin',
				heading: 'Why people move on from Joplin in 2026',
				paragraphs: [
					'Joplin still gets several fundamentals right. The app is open source, runs on desktop, mobile, and the terminal, ships a dependable browser web clipper, and encrypts your notes before sending them to Dropbox, OneDrive, Nextcloud, WebDAV, S3, or Joplin Cloud. For a pure digital filing cabinet that syncs for free over storage you already own, it remains easy to recommend.',
					'The friction shows up once your notes need to work alongside other tools or carry daily execution. Joplin stores notes inside a local SQLite database and writes sync targets as flat files with hexadecimal UUID names such as 1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d.md. You cannot browse your folder tree in Finder, run ripgrep across readable filenames, open a notebook cleanly in VS Code, or commit a clean diff to Git.',
					'Day-to-day workflows expose three other limits. The Electron desktop UI feels dated and heavy compared with newer native tools. To-dos are checkbox notes with an alarm rather than a real task, project, and calendar workspace. AI support lives in fragmented desktop-only community plugins that break across updates and rarely handle background workflows.',
				],
				figure: {
					src: '/blog/apps/joplin.webp',
					alt: 'Joplin desktop and mobile interfaces showing notebooks, tags, note list, checklist, table, and images',
					caption:
						'Joplin on desktop and mobile with notebooks and tags on the left, a searchable note list, and a note mixing checklists, a table, and attached images.',
					width: 1920,
					height: 1170,
				},
			},
			{
				id: 'quick-comparison',
				heading: 'How the 7 Joplin alternatives compare',
				paragraphs: [
					'Each of these seven apps replaces a different side of Joplin. Some give you readable Markdown folders on disk, others prioritize polished mobile E2EE apps, and a few add full databases or persistent AI agents.',
				],
				table: {
					headers: ['Tool', 'Format & E2EE', 'Best for'],
					rows: [
						[
							'Noura',
							'Plain .md folder (disposable SQLite cache); MIT self-hosted or hosted E2EE sync',
							'MIT native Rust workspace with Tasks, Projects, Calendar, Transcription, and Orbs',
						],
						[
							'Obsidian',
							'Plain .md folder; paid E2EE Obsidian Sync (closed source)',
							'Power users who want iOS/Android apps and 2,000+ community plugins',
						],
						[
							'Notesnook',
							'Encrypted local DB; zero-knowledge E2EE cloud or self-hosted sync server',
							'Open-source rich-text notebooks with polished iOS, Android, and web apps',
						],
						[
							'Standard Notes',
							'Encrypted DB; audited E2EE sync (hosted or self-hosted)',
							'Long-term private archives where security audits matter most',
						],
						[
							'TriliumNext',
							'SQLite document.db; self-hosted sync server (AGPL-3.0)',
							'Deep hierarchical note trees with note cloning and a free web UI',
						],
						[
							'Logseq',
							'Logseq OG (.md, maintenance) or Logseq DB (SQLite + Markdown Mirror)',
							'Daily bullet outliners who want bidirectional block links and supertags',
						],
						[
							'Anytype',
							'Local encrypted object store; P2P + E2EE backup or self-hosted any-sync',
							'Offline-first Notion-style objects and relations on desktop and mobile',
						],
					],
				},
			},
			{
				id: 'noura',
				heading: '1. Noura: plain Markdown folders, native Rust speed, and built-in Orbs',
				paragraphs: [
					'Noura is an MIT-licensed desktop workspace written in Rust with egui for macOS, Windows, and Linux. Every note, task, project brief, calendar entry, meeting transcript, and AI chat lives as an ordinary Markdown file inside a normal folder on your drive. A local index.sqlite file speeds up full-text search, and you can delete it at any time without losing data because Noura rebuilds the exact same state from your files.',
					'Sync stays optional and end-to-end encrypted before bytes leave your device. Because the official sync server is also MIT open source, you can self-host it on a small VPS with SQLite or scale it on PostgreSQL and S3 for zero software cost. If you prefer hosted E2EE sync, plans start with a Free tier (100 MB, 1 workspace, up to 4 members), followed by Standard ($4/mo yearly or $5 monthly for 1 GB) and Plus ($8/mo yearly or $10 monthly for 10 GB).',
					'Where Joplin stops at checkbox notes, Noura ships first-party WebAssembly plugins you can toggle per folder: Tasks (Today, Next 7 days, All, and My lists), Projects (Board, List, and Files), Calendar (month, week, and day views with dated tasks), and local offline Dictation and Meeting Transcription. Every plugin uses the same sandboxed interface available to third-party authors and writes plain Markdown back to your folder.',
					'In 2026, AI workflows have moved past basic chat sidebars to persistent, long-running agents: tools like OpenClaw running locally, or Claude Duet, Grok Bot, Meta Muse, and Manus running inside hosted cloud VMs. Cloud VMs carry real custody risk (Manus had to wipe months of user data during its 2026 Meta unwind). Noura builds persistent agents, called Orbs, directly into your local workspace. Each Orb runs from plain Markdown instructions and writes persistent Markdown memory in your folder, supports schedules and triggers, enforces scoped Grants and Rule of Two safety gating against prompt injection, and connects to BYOK API keys, ChatGPT Plus/Pro, or local Ollama models.',
				],
				bullets: [
					'Pros: real human-readable .md folders (no UUID filenames), fast native Rust UI, MIT client and E2EE sync server, built-in Tasks, Projects, Calendar, offline Transcription, and Orbs.',
					'Cons: desktop-only today on macOS, Windows, and Linux (mobile apps are on the roadmap), no built-in browser web clipper yet, and a smaller third-party plugin library than Obsidian or Joplin.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura desktop app showing native Tasks views (Today, Next 7 days, All, My lists) backed by plain Markdown files',
					caption:
						'Noura Tasks ships as a built-in WebAssembly plugin with Today, Next 7 days, All, and My lists views stored as plain Markdown inside your workspace folder.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'obsidian',
				heading: '2. Obsidian: plain Markdown vault with the deepest plugin catalog',
				paragraphs: [
					'Obsidian is the most common landing spot for Joplin users who want real .md files on disk plus mobile apps right away. Open any folder as a vault, edit notes in any external editor, sync with Git or Syncthing if you want, or pay for Obsidian Sync for native end-to-end encrypted multi-device sync across macOS, Windows, Linux, iOS, and Android.',
					'Its community catalog of more than 2,000 plugins covers almost any workflow, from Dataview tables and Kanban boards to spaced repetition and web clipping via the official Obsidian Web Clipper. That flexibility comes with real trade-offs if you picked Joplin for open-source principles or lightweight built-in tasks.',
				],
				bullets: [
					'Pros: readable plain Markdown files, mature iOS and Android apps, official web clipper, huge plugin catalog, and strong backlink/graph tooling.',
					'Cons: closed-source desktop app and sync server, Electron memory overhead, paid official sync from day one with no self-hosted sync server, and tasks/calendars rely on community plugins and inline emoji syntax.',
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
				id: 'notesnook',
				heading: '3. Notesnook: open-source E2EE rich-text notes with strong mobile apps',
				paragraphs: [
					'If you liked Joplin for open-source privacy and notebooks rather than plain text files on disk, Notesnook feels like a cleaner, more modern replacement. Its interface resembles Evernote with nested notebooks, tags, reminders, encrypted attachments, and fast apps across desktop, web, iOS, and Android.',
					'Everything is end-to-end encrypted by default, and Notesnook publishes an open-source self-hostable sync server via Docker if you do not want to pay for its cloud plans (Essential around $20/year, Pro around $90/year). Like Joplin, Notesnook still stores your notes inside an encrypted database instead of an ordinary folder of .md files.',
				],
				bullets: [
					'Pros: open source, zero-knowledge E2EE by default, polished mobile and web apps, self-hostable Docker sync server, and a clean rich-text editor.',
					'Cons: database-backed storage instead of plain Markdown folders, free cloud tier limits notebooks and attachments, minimal project/calendar tools, and no built-in local AI agent runtime.',
				],
				figure: {
					src: '/blog/apps/notesnook.webp',
					alt: 'Notesnook dark-mode interface with notebooks and tags, note list, and a rich-text note with checklist and table',
					caption:
						'Notesnook in dark mode with three panes: notebooks and tags on the left, note summaries in the middle, and a rich-text editor with checklists and a table.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'standard-notes',
				heading: '4. Standard Notes: audited E2EE notes built for long-term privacy',
				paragraphs: [
					'Standard Notes prioritizes privacy guarantees and longevity over workspace features. Its client apps and sync server are open source, its encryption has undergone independent security audits, and its sync engine works reliably across desktop, web, iOS, and Android.',
					'The free plan covers unlimited encrypted plain-text notes and devices, which suits minimalist note-takers. Unlocking Markdown editors, rich-text formatting, nested folders, and file attachments requires paid Productivity or Professional plans (roughly $90 to $120 per year) unless you run your own self-hosted server and extensions.',
				],
				bullets: [
					'Pros: independently audited E2EE, open-source client and self-hostable server, dependable cross-platform sync including web and mobile, and a strong privacy track record.',
					'Cons: notes live in an encrypted database instead of a readable Markdown folder, Markdown editing sits behind expensive hosted tiers, and there is no native project board, calendar, or agent workflow.',
				],
				figure: {
					src: '/blog/apps/standard-notes.webp',
					alt: 'Standard Notes three-pane desktop interface with views, nested tags, pinned notes, and a Markdown editor',
					caption:
						'Standard Notes desktop layout with saved views and nested tags on the left, pinned notes and task progress in the middle, and the note editor on the right.',
					width: 1074,
					height: 516,
				},
			},
			{
				id: 'triliumnext',
				heading: '5. TriliumNext: deep hierarchical note trees and a free self-hosted web UI',
				paragraphs: [
					'TriliumNext (the official AGPL-3.0 community successor to Trilium Notes since June 2025) appeals to Joplin users who outgrew flat notebooks and want a deep, infinite tree. You can clone a note into multiple branches, hoist a subtree to focus on one project, write in a CKEditor 5 WYSIWYG editor, and keep daily logs with #calendarRoot Day Notes.',
					'Self-hosting TriliumNext gives you a full browser interface at no cost. Still, TriliumNext inherits Joplin’s core storage complaint: every note lives inside a single SQLite file (document.db). Client and server versions stay tightly locked together during sync, tasks require custom templates and JavaScript scripting, and mobile support remains thin (an Android Capacitor app with no background sync and no official iOS app).',
				],
				bullets: [
					'Pros: AGPL-3.0 open source, infinite hierarchy with cloning and hoisting, rich CKEditor 5 editing, and a free self-hosted web UI.',
					'Cons: everything sits inside SQLite document.db, version-locked sync, utilitarian UI, weak mobile sync with no official iOS app, and no native task or project manager.',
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
				id: 'logseq',
				heading: '6. Logseq: open-source outliner after its July 2026 database split',
				paragraphs: [
					'Logseq built its reputation on daily journals, bullet outlining, and bidirectional block links over local Markdown files. For people who think in nested bullets and backlinks rather than Joplin’s notebook folders, it offers a fast way to capture meeting notes and research.',
					'The July 2026 architecture split is important to understand before migrating. Logseq now runs on two tracks: Logseq OG keeps direct plain Markdown and Org folders on disk, but sits in maintenance mode with no new feature development. Active work moved to Logseq DB, which stores your graph in SQLite to support supertags, typed properties, and faster sync, with an optional Markdown Mirror projecting text copies to disk instead of editing raw .md files directly.',
				],
				bullets: [
					'Pros: AGPL open source, strong outliner and daily journal workflow, bidirectional block references, and typed properties in Logseq DB.',
					'Cons: Logseq OG is in maintenance mode while Logseq DB moves back to SQLite storage; outlining feels awkward for long-form documents, and mobile/sync polish still lags dedicated notes apps.',
				],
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
				id: 'anytype',
				heading: '7. Anytype: local-first E2EE object workspace with P2P sync',
				paragraphs: [
					'Anytype combines local-first end-to-end encryption with Notion-style typed objects, relations, and custom views. Devices on the same local network sync peer-to-peer with no server at all, and the free plan adds 100 MB of encrypted remote backup across desktop, iOS, and Android. Self-hosters can also deploy the official any-sync Docker stack.',
					'If you are leaving Joplin specifically to get readable Markdown files on disk, Anytype will feel like a sideways move. It stores objects in a local binary/SQLite store that requires export to produce Markdown, its client uses a source-available license, not an OSI open-source license, and the official self-hosted stack pulls in MongoDB, Redis, and S3.',
				],
				bullets: [
					'Pros: strong local-first E2EE, free LAN P2P sync plus 100 MB encrypted remote backup, desktop and mobile apps, and rich typed objects.',
					'Cons: no direct plain Markdown folder on disk, source-available client license, steeper learning curve than notebooks, and a heavy multi-container self-hosting stack.',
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
				id: 'how-to-migrate-from-joplin',
				heading: 'Moving your notes out of Joplin cleanly',
				paragraphs: [
					'Do not try to copy Joplin’s sync folder from Dropbox, Nextcloud, or WebDAV into another app. Those files carry opaque UUID names and internal metadata headers that only Joplin understands.',
					'Instead, open Joplin on desktop, choose File > Export all > MD - Markdown + Front Matter, and pick an empty destination folder. Joplin writes out your notebook hierarchy as ordinary subdirectories, names each file after its note title, preserves creation dates and tags in YAML frontmatter, and places attachments in a local _resources folder.',
					'From there, point Noura (or Obsidian) straight at that exported folder. Noura opens the Markdown files in place without importing them into a hidden database, leaves unchanged notes byte-for-byte identical, and lets you enable Tasks, Projects, Calendar, Transcription, or Orbs whenever you want them.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop app showing a human-readable Markdown folder tree beside an open note',
					caption:
						'After exporting from Joplin as Markdown + Front Matter, Noura reads your notebooks as ordinary folders and .md files directly on disk.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Pick Noura if you want MIT open source, real plain-Markdown folders, a fast native Rust UI, MIT self-hosted E2EE sync, built-in Tasks/Projects/Calendar/Transcription, and local Orbs.',
			'Pick Obsidian if iOS/Android apps and 2,000+ plugins matter more than open-source code, or Notesnook and Standard Notes if you want audited E2EE mobile apps over plain .md files.',
			'Always export from Joplin using MD - Markdown + Front Matter instead of copying its UUID-named sync directory.',
		],
		relatedLinks: [
			{
				label: 'Why SQLite is a disposable cache in Noura',
				href: '/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Self-host encrypted Markdown sync on a $5 VPS',
				href: '/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Sandboxing AI agents with the Rule of Two',
				href: '/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: 'Why are Joplin sync files named with random letters and numbers?',
				answer:
					'Joplin stores your working notes in a local SQLite database and serializes each note, notebook, tag, and attachment as a flat UUID-named file (such as 1a2b3c4d...md) on your sync target. That makes conflict handling simpler for Joplin, while preventing you from browsing or editing your synced notes directly as a readable folder tree.',
			},
			{
				question: 'Which Joplin alternative gives me both plain Markdown folders and open-source E2EE sync?',
				answer:
					'Noura stores every note, task, project, calendar item, and transcript as plain Markdown files in an ordinary folder and ships both the Rust desktop app and the end-to-end encrypted sync server under the MIT license. You can self-host the server on SQLite or PostgreSQL, or use hosted E2EE plans starting with a Free 100 MB tier.',
			},
			{
				question: 'What is the best Joplin alternative if I need iOS and Android apps right now?',
				answer:
					'Choose Obsidian if you want plain Markdown files on mobile with paid E2EE sync, or choose Notesnook or Standard Notes if you want open-source, end-to-end encrypted mobile apps and do not need raw .md files on disk. Noura currently ships native desktop apps for macOS, Windows, and Linux, with mobile apps on the roadmap.',
			},
			{
				question: 'Can I keep using WebDAV or Dropbox to sync without paying?',
				answer:
					'With plain-folder apps like Noura or Obsidian, you can sync the folder locally with Syncthing or Git, though third-party cloud drives are not end-to-end encrypted on their own. Noura gives you a free 100 MB hosted E2EE tier and a free MIT self-hosted E2EE sync server you can run on a $5 VPS.',
			},
			{
				question: 'How do I export Joplin notes without losing tags and folder structure?',
				answer:
					'In the Joplin desktop app, use File > Export all > MD - Markdown + Front Matter. That preserves your notebook folder tree, note titles, tags, and dates in standard YAML frontmatter, which Noura and Obsidian both read cleanly.',
			},
		],
	},
	fr: {
		slug: 'best-joplin-alternatives',
		title: 'Les 7 meilleures alternatives à Joplin en 2026',
		metaTitle: '7 meilleures alternatives à Joplin en 2026 | Noura',
		description:
			'Comparez les 7 meilleures alternatives à Joplin en 2026 : vrais dossiers Markdown, synchro chiffrée E2EE, tâches natives et agents IA sans fichiers UUID.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '10 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Joplin s’est bâti une solide réputation grâce à ses notes Markdown libres et sa synchronisation chiffrée de bout en bout gratuite via Dropbox, OneDrive, WebDAV ou Nextcloud. En 2026, ceux qui cherchent une alternative à Joplin se heurtent presque toujours aux mêmes quatre limites : une base SQLite locale accompagnée de fichiers de synchro nommés par UUID, une interface Electron datée, des tâches réduites à des cases à cocher et des extensions IA réservées au bureau. Voici sept remplacements concrets et ce que chacun fait bien.',
		heroVisual: {
			src: '/blog/best-joplin-alternatives-fr.webp',
			alt: 'Visuel comparatif des 7 meilleures alternatives à Joplin en 2026 avec Noura, Obsidian, Notesnook, Standard Notes, TriliumNext, Logseq et Anytype',
			caption:
				'Sept alternatives libres ou locales à Joplin comparées selon le format des fichiers, le chiffrement E2EE, les tâches et les flux IA.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-people-leave-joplin',
				heading: 'Pourquoi beaucoup quittent Joplin en 2026',
				paragraphs: [
					'Joplin conserve de vraies qualités. Le logiciel est libre, tourne sur ordinateur, mobile et terminal, dispose d’un bon module de capture web et chiffre vos notes côté client avant de les envoyer vers Dropbox, OneDrive, Nextcloud, WebDAV, S3 ou Joplin Cloud. Pour un classeur numérique simple synchronisé sans abonnement sur un stockage existant, il reste fiable.',
					'Les limites apparaissent dès que vos notes doivent cohabiter avec d’autres outils ou porter votre organisation quotidienne. Joplin stocke vos notes dans une base SQLite locale et écrit sur la cible de synchronisation des fichiers plats aux noms hexadécimaux opaques comme 1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d.md. Impossible de parcourir vos carnets dans le Finder, de lancer ripgrep sur des noms lisibles, d’ouvrir un dossier proprement dans VS Code ou de suivre un historique lisible dans Git.',
					'Trois autres points pèsent au quotidien. L’interface Electron accuse son âge et consomme de la mémoire. Les tâches se limitent à des notes à cocher avec alarme, sans vrai système de projets ni calendrier. Enfin, l’IA passe par des modules communautaires disparates qui ne tournent que sur ordinateur et gèrent mal les tâches récurrentes.',
				],
				figure: {
					src: '/blog/apps/joplin.webp',
					alt: 'Interfaces bureau et mobile de Joplin montrant carnets, étiquettes, liste de notes, cases à cocher, tableau et images',
					caption:
						'Joplin sur bureau et mobile avec carnets et étiquettes à gauche, liste de notes et éditeur mêlant cases à cocher, tableau et images.',
					width: 1920,
					height: 1170,
				},
			},
			{
				id: 'quick-comparison',
				heading: 'Comparatif des 7 alternatives à Joplin',
				paragraphs: [
					'Ces sept outils remplacent chacun un pan précis de Joplin : dossiers Markdown lisibles sur disque, applications mobiles chiffrées prêtes à l’emploi, bases structurées ou agents IA persistants.',
				],
				table: {
					headers: ['Outil', 'Format et chiffrement E2EE', 'Idéal pour'],
					rows: [
						[
							'Noura',
							'Dossier .md ordinaire (cache SQLite jetable) ; synchro E2EE MIT auto-hébergée ou hébergée',
							'Espace Rust natif sous licence MIT avec Tâches, Projets, Calendrier, Transcription et Orbs',
						],
						[
							'Obsidian',
							'Dossier .md ordinaire ; Obsidian Sync E2EE payant (code fermé)',
							'Utilisateurs voulant iOS/Android dès aujourd’hui et plus de 2 000 modules',
						],
						[
							'Notesnook',
							'Base locale chiffrée ; nuage E2EE ou serveur de synchro auto-hébergé',
							'Carnets en texte riche libres avec d’excellentes applications mobiles et web',
						],
						[
							'Standard Notes',
							'Base chiffrée ; synchro E2EE auditée (hébergée ou auto-hébergée)',
							'Archives privées à long terme où les audits de sécurité priment',
						],
						[
							'TriliumNext',
							'SQLite document.db ; serveur de synchro auto-hébergé (AGPL-3.0)',
							'Arborescences infinies avec clonage de notes et interface web gratuite',
						],
						[
							'Logseq',
							'Logseq OG (.md, maintenance) ou Logseq DB (SQLite + Markdown Mirror)',
							'Prise de notes en listes hiérarchiques avec liens par blocs et supertags',
						],
						[
							'Anytype',
							'Base d’objets chiffrée locale ; P2P + sauvegarde E2EE ou any-sync',
							'Objets et relations façon Notion hors ligne sur ordinateur et mobile',
						],
					],
				},
			},
			{
				id: 'noura',
				heading: '1. Noura : vrais dossiers Markdown, vitesse Rust native et Orbs intégrés',
				paragraphs: [
					'Noura est un espace de travail de bureau sous licence MIT, écrit en Rust avec egui pour macOS, Windows et Linux. Chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et conversation IA vit sous forme de fichier Markdown ordinaire dans un dossier classique sur votre disque. Un fichier local index.sqlite accélère la recherche plein texte et reste jetable : supprimez-le à tout moment, Noura reconstruit exactement le même état à partir de vos fichiers.',
					'La synchronisation demeure facultative et chiffrée de bout en bout avant qu’un octet ne quitte votre appareil. Comme le serveur officiel est aussi sous licence MIT, vous pouvez l’auto-héberger gratuitement sur un petit VPS avec SQLite ou le déployer sur PostgreSQL et S3. Si vous préférez l’hébergement géré chiffré, le forfait Gratuit offre 100 Mo (1 espace, jusqu’à 4 membres), Standard coûte 4 $/mois en annuel (5 $/mois mensuel pour 1 Go) et Plus coûte 8 $/mois en annuel (10 $/mois mensuel pour 10 Go).',
					'Là où Joplin s’arrête aux notes à cocher, Noura livre des extensions WebAssembly officielles activables dossier par dossier : Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes), Projets (Tableau, Liste, Fichiers), Calendrier (vues mois, semaine et jour reliées aux tâches datées), ainsi que Dictée et Transcription de réunions hors ligne en local. Chaque extension utilise exactement la même frontière de permissions que les modules tiers et écrit en Markdown dans votre dossier.',
					'En 2026, l’IA dans les outils de travail a dépassé le simple panneau de chat pour passer aux agents persistants de longue durée : OpenClaw en local, ou Claude Duet, Grok Bot, Meta Muse et Manus dans des machines virtuelles hébergées. Garder la mémoire d’un agent dans une VM tierce comporte un risque concret, comme lorsque Manus a dû effacer des mois de données utilisateurs lors de sa séparation de Meta en 2026. Noura intègre des agents persistants, les Orbs, directement dans votre dossier local. Chaque Orb suit des consignes en Markdown, conserve sa mémoire en Markdown dans votre dossier, tourne sur horaire ou déclencheur, applique des mandats signés (Grants) et la règle des deux contre l’injection de prompt, avec vos clés API (BYOK), ChatGPT Plus/Pro ou Ollama en local.',
				],
				bullets: [
					'Points forts : vrais dossiers .md lisibles (aucun fichier UUID), interface native rapide en Rust, client et serveur E2EE sous licence MIT, Tâches, Projets, Calendrier, Transcription locale et Orbs intégrés.',
					'Limites : bureau uniquement pour l’instant sur macOS, Windows et Linux (le mobile est sur la feuille de route), pas encore d’extension de capture web intégrée et catalogue d’extensions tierces plus jeune que celui d’Obsidian ou Joplin.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'L’application Noura affichant les vues natives Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes) stockées en Markdown',
					caption:
						'L’extension Tâches intégrée à Noura offre les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes sur de simples fichiers Markdown dans votre dossier.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'obsidian',
				heading: '2. Obsidian : coffre Markdown pur et immense catalogue de modules',
				paragraphs: [
					'Obsidian attire souvent les utilisateurs de Joplin qui veulent de vrais fichiers .md sur disque avec des applications mobiles déjà mûres. Vous ouvrez n’importe quel dossier comme coffre, éditez vos notes dans n’importe quel éditeur externe, synchronisez avec Git ou Syncthing si besoin, ou prenez Obsidian Sync pour une synchronisation chiffrée de bout en bout sur macOS, Windows, Linux, iOS et Android.',
					'Son répertoire de plus de 2 000 modules communautaires couvre presque tous les usages, des requêtes Dataview aux tableaux Kanban et au module officiel Obsidian Web Clipper. En contrepartie, il faut accepter un logiciel fermé et une gestion de tâches assemblée par extensions.',
				],
				bullets: [
					'Points forts : fichiers Markdown lisibles, applications iOS et Android mûres, capture web officielle, vaste répertoire de modules et liens bidirectionnels solides.',
					'Limites : application et serveur de synchro à code fermé, empreinte mémoire d’Electron, synchronisation officielle payante dès le premier jour sans serveur auto-hébergé officiel, et tâches/calendriers reposant sur des modules tiers.',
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
				id: 'notesnook',
				heading: '3. Notesnook : notes chiffrées libres avec de très bonnes applis mobiles',
				paragraphs: [
					'Si vous aviez choisi Joplin pour le chiffrement libre et les carnets plutôt que pour des fichiers texte sur disque, Notesnook propose une interface nettement plus moderne. Elle rappelle Evernote avec carnets imbriqués, étiquettes, rappels, pièces jointes chiffrées et applications rapides sur ordinateur, web, iOS et Android.',
					'Le chiffrement de bout en bout est actif par défaut, et Notesnook publie un serveur de synchronisation libre déployable via Docker pour éviter les forfaits payants (Essential autour de 20 $/an, Pro autour de 90 $/an). Comme Joplin, Notesnook range toutefois vos notes dans une base chiffrée plutôt que dans un dossier de fichiers .md.',
				],
				bullets: [
					'Points forts : code libre, chiffrement E2EE par défaut, applications mobiles et web soignées, serveur de synchro Docker auto-hébergeable et éditeur riche agréable.',
					'Limites : stockage en base de données plutôt qu’en dossiers Markdown, quotas sur l’offre gratuite hébergée, peu d’outils de projet ou calendrier et aucun moteur d’agents IA locaux.',
				],
				figure: {
					src: '/blog/apps/notesnook.webp',
					alt: 'Interface sombre de Notesnook avec carnets, étiquettes, liste de notes et éditeur riche contenant liste et tableau',
					caption:
						'Notesnook en mode sombre avec sa disposition à trois volets : carnets et étiquettes à gauche, aperçus au centre et éditeur riche avec cases à cocher et tableau.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'standard-notes',
				heading: '4. Standard Notes : confidentialité E2EE auditée pour le long terme',
				paragraphs: [
					'Standard Notes privilégie la sûreté cryptographique et la pérennité plutôt que l’accumulation de fonctions. Ses applications et son serveur de synchronisation sont libres, son chiffrement a fait l’objet d’audits indépendants et la synchronisation reste très fiable sur ordinateur, web, iOS et Android.',
					'L’offre gratuite permet des notes texte chiffrées illimitées sur tous vos appareils, ce qui convient aux adeptes de sobriété. Pour débloquer les éditeurs Markdown et texte riche, les dossiers imbriqués et les pièces jointes hébergées, il faut passer aux forfaits Productivity ou Professional (environ 90 à 120 $/an), sauf à auto-héberger votre propre serveur.',
				],
				bullets: [
					'Points forts : chiffrement E2EE audité, client et serveur auto-hébergeable libres, synchronisation très stable sur toutes les plateformes et excellente réputation sécurité.',
					'Limites : base chiffrée au lieu de dossiers Markdown ordinaires, édition Markdown réservée aux offres payantes élevées et absence de tableaux de projets, calendrier ou agents IA.',
				],
				figure: {
					src: '/blog/apps/standard-notes.webp',
					alt: 'Interface bureau à trois volets de Standard Notes avec vues, étiquettes imbriquées, notes épinglées et éditeur',
					caption:
						'Standard Notes sur bureau avec vues et étiquettes imbriquées à gauche, notes épinglées et suivi de tâches au centre, et éditeur à droite.',
					width: 1074,
					height: 516,
				},
			},
			{
				id: 'triliumnext',
				heading: '5. TriliumNext : arborescence infinie et interface web auto-hébergée gratuite',
				paragraphs: [
					'TriliumNext (successeur officiel sous licence AGPL-3.0 de Trilium Notes depuis juin 2025) plaît aux utilisateurs de Joplin qui trouvent les carnets trop rigides. Vous pouvez cloner une même note dans plusieurs branches, isoler une sous-arborescence sur un projet précis, rédiger dans CKEditor 5 et tenir un journal avec #calendarRoot.',
					'L’auto-hébergement offre gratuitement un accès complet dans le navigateur. En revanche, TriliumNext garde le principal défaut de stockage de Joplin : tout vit dans un seul fichier SQLite (document.db). Les versions client et serveur doivent rester alignées pour synchroniser, les tâches exigent des modèles et du JavaScript maison, l’application Android Capacitor n’a pas de synchro en arrière-plan et aucune application iOS officielle n’existe.',
				],
				bullets: [
					'Points forts : licence AGPL-3.0, arborescence infinie avec clonage et ciblage de branches, éditeur CKEditor 5 complet et interface web auto-hébergée gratuite.',
					'Limites : base SQLite document.db unique, synchronisation verrouillée par version, interface utilitaire, mobile limité sans appli iOS officielle et pas de gestionnaire de tâches natif.',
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
				id: 'logseq',
				heading: '6. Logseq : outliner libre après la scission base de données de juillet 2026',
				paragraphs: [
					'Logseq s’est fait connaître par son journal quotidien, ses listes hiérarchiques et ses références par blocs sur fichiers Markdown locaux. Si vous réfléchissez par puces imbriquées et rétro-liens plutôt que par carnets façon Joplin, la capture d’idées y est très rapide.',
					'Avant de migrer, il faut tenir compte de la scission de juillet 2026. Logseq suit désormais deux voies : Logseq OG conserve les dossiers Markdown et Org directs sur disque, mais passe en mode maintenance sans nouvelles fonctions. Le développement actif porte sur Logseq DB, adossé à SQLite pour les supertags, les propriétés typées et la synchro, avec un mode Markdown Mirror qui projette des copies texte sur disque sans édition directe des fichiers .md.',
				],
				bullets: [
					'Points forts : licence AGPL, journal quotidien et hiérarchie par puces efficaces, références par blocs et propriétés typées dans Logseq DB.',
					'Limites : Logseq OG figé en maintenance pendant que Logseq DB revient au stockage SQLite ; format en puces moins adapté aux longs documents et synchro mobile moins mature.',
				],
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
				id: 'anytype',
				heading: '7. Anytype : espace d’objets chiffré local avec synchronisation P2P',
				paragraphs: [
					'Anytype marie chiffrement local de bout en bout et objets typés reliés façon Notion. Sur un même réseau local, vos appareils se synchronisent en pair-à-pair sans serveur, et l’offre gratuite ajoute 100 Mo de sauvegarde distante chiffrée sur ordinateur, iOS et Android. Les auto-hébergeurs peuvent aussi déployer la pile Docker officielle any-sync.',
					'Si vous quittez Joplin pour retrouver des fichiers Markdown lisibles sur votre disque, Anytype ne résout pas ce point : les données restent dans une base locale d’objets binaire/SQLite qui demande un export pour produire du Markdown. Le client utilise une licence à code source visible non certifiée OSI, et l’auto-hébergement officiel mobilise MongoDB, Redis et S3.',
				],
				bullets: [
					'Points forts : chiffrement E2EE local solide, synchro P2P gratuite sur réseau local plus 100 Mo distants, applications ordinateur et mobile, objets typés riches.',
					'Limites : pas de dossier Markdown natif sur disque, licence client à code source visible, prise en main plus complexe que des carnets et pile auto-hébergée lourde.',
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
				id: 'how-to-migrate-from-joplin',
				heading: 'Exporter proprement vos notes depuis Joplin',
				paragraphs: [
					'Évitez de copier directement le dossier de synchronisation Joplin depuis Dropbox, Nextcloud ou WebDAV vers une autre application. Ces fichiers portent des noms UUID opaques et des métadonnées internes que seul Joplin sait relire.',
					'Ouvrez plutôt Joplin sur ordinateur, cliquez sur Fichier > Tout exporter > MD - Markdown + Front Matter, puis choisissez un dossier vide. Joplin recrée vos carnets sous forme de sous-dossiers lisibles, nomme chaque fichier d’après le titre de la note, garde les dates et étiquettes en entête YAML et range les pièces jointes dans _resources.',
					'Pointez ensuite Noura (ou Obsidian) directement vers ce dossier exporté. Noura lit vos fichiers Markdown sur place sans les importer dans une base cachée, laisse les notes inchangées identiques octet pour octet et vous permet d’activer Tâches, Projets, Calendrier, Transcription ou les Orbs selon vos besoins.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'L’application Noura affichant une arborescence de dossiers Markdown lisibles à côté d’une note ouverte',
					caption:
						'Après un export Joplin en Markdown + Front Matter, Noura ouvre vos carnets comme des dossiers et fichiers .md ordinaires sur disque.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Choisissez Noura pour le code libre MIT, de vrais dossiers Markdown, une interface native Rust, la synchro E2EE auto-hébergeable, Tâches/Projets/Calendrier/Transcription intégrés et les Orbs locaux.',
			'Choisissez Obsidian si iOS/Android et plus de 2 000 modules priment sur le code libre, ou Notesnook et Standard Notes pour des applis mobiles E2EE auditées sans fichiers .md bruts.',
			'Exportez toujours depuis Joplin via MD - Markdown + Front Matter plutôt que de copier son répertoire de synchronisation aux noms UUID.',
		],
		relatedLinks: [
			{
				label: 'Pourquoi SQLite reste un cache jetable dans Noura',
				href: '/fr/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Auto-héberger la synchro Markdown chiffrée sur un VPS à 5 $',
				href: '/fr/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Isoler les agents IA avec la règle des deux',
				href: '/fr/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question:
					'Pourquoi les fichiers synchronisés par Joplin portent-ils des noms aléatoires ?',
				answer:
					'Joplin enregistre vos notes dans une base SQLite locale et écrit chaque note, carnet, étiquette et pièce jointe sous forme de fichier plat nommé par UUID (comme 1a2b3c4d...md) sur la cible de synchronisation. Ce format simplifie la gestion des conflits pour Joplin, mais empêche de parcourir ou modifier directement vos notes comme des dossiers lisibles.',
			},
			{
				question:
					'Quelle alternative à Joplin réunit dossiers Markdown ordinaires et synchro E2EE libre ?',
				answer:
					'Noura stocke chaque note, tâche, projet, entrée de calendrier et transcription en Markdown ordinaire dans un dossier classique, et publie le client Rust comme le serveur de synchronisation chiffré sous licence MIT. Vous pouvez auto-héberger le serveur sur SQLite ou PostgreSQL, ou choisir la synchro hébergée dès l’offre Gratuite de 100 Mo.',
			},
			{
				question:
					'Quelle alternative choisir si j’ai besoin d’applications iOS et Android dès maintenant ?',
				answer:
					'Prenez Obsidian si vous voulez des fichiers Markdown sur mobile avec synchro E2EE payante, ou Notesnook et Standard Notes si vous voulez des applications mobiles libres chiffrées sans exiger de fichiers .md bruts sur disque. Noura fonctionne aujourd’hui sur macOS, Windows et Linux, et les versions mobiles suivent sur la feuille de route.',
			},
			{
				question:
					'Puis-je continuer à synchroniser gratuitement sans payer d’abonnement ?',
				answer:
					'Avec un outil sur dossier local comme Noura ou Obsidian, vous pouvez utiliser Syncthing ou Git, même si un nuage tiers n’est pas chiffré de bout en bout par défaut. Noura propose un forfait hébergé E2EE gratuit de 100 Mo ainsi qu’un serveur officiel MIT gratuit à auto-héberger sur un VPS à 5 $.',
			},
			{
				question:
					'Comment exporter mes notes Joplin sans perdre mes carnets ni mes étiquettes ?',
				answer:
					'Dans Joplin sur ordinateur, utilisez Fichier > Tout exporter > MD - Markdown + Front Matter. Cet export conserve l’arborescence des carnets en dossiers, les titres des notes, les dates et les étiquettes en entête YAML lisible directement par Noura ou Obsidian.',
			},
		],
	},
	es: {
		slug: 'best-joplin-alternatives',
		title: 'Las 7 mejores alternativas a Joplin en 2026',
		metaTitle: '7 mejores alternativas a Joplin en 2026 | Noura',
		description:
			'Compara las 7 mejores alternativas a Joplin en 2026 para carpetas Markdown simples, cifrado E2EE, tareas nativas y agentes IA sin archivos UUID opacos.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '10 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Joplin se ganó una comunidad fiel con notas Markdown de código abierto y sincronización cifrada de extremo a extremo gratuita sobre Dropbox, OneDrive, WebDAV y Nextcloud. Quienes buscan alternativas a Joplin en 2026 suelen chocar con los mismos cuatro muros: notas atrapadas en SQLite local y archivos de sincronización con nombres UUID, una interfaz Electron envejecida, tareas reducidas a casillas y plugins de IA limitados al escritorio. Aquí tienes siete reemplazos prácticos y dónde encaja cada uno.',
		heroVisual: {
			src: '/blog/best-joplin-alternatives-es.webp',
			alt: 'Tarjeta comparativa de las 7 mejores alternativas a Joplin en 2026 con Noura, Obsidian, Notesnook, Standard Notes, TriliumNext, Logseq y Anytype',
			caption:
				'Siete alternativas abiertas o locales a Joplin comparadas en formato de almacenamiento, cifrado de extremo a extremo, tareas y flujos de IA.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-people-leave-joplin',
				heading: 'Por qué muchos dejan atrás Joplin en 2026',
				paragraphs: [
					'Joplin sigue haciendo bien varias bases importantes. Es código abierto, funciona en escritorio, móvil y terminal, incluye un recortador web confiable y cifra tus notas antes de subirlas a Dropbox, OneDrive, Nextcloud, WebDAV, S3 o Joplin Cloud. Como archivador digital que sincroniza gratis sobre almacenamiento que ya pagas, sigue siendo fácil de recomendar.',
					'La fricción aparece en cuanto tus notas deben convivir con otras herramientas o sostener la ejecución diaria. Joplin guarda las notas en una base SQLite local y escribe los destinos de sincronización como archivos planos con nombres hexadecimales UUID como 1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d.md. No puedes explorar tu árbol de carpetas en Finder, lanzar ripgrep sobre nombres legibles, abrir una libreta limpia en VS Code ni hacer un diff claro en Git.',
					'El día a día revela otros tres límites. La interfaz Electron de escritorio se siente anticuada y pesada frente a aplicaciones nativas más recientes. Las tareas son notas con casilla de verificación y una alarma, no un verdadero espacio de tareas, proyectos y calendario. Y la IA depende de plugins comunitarios fragmentados exclusivos de escritorio que se rompen al actualizar y rara vez atienden flujos en segundo plano.',
				],
				figure: {
					src: '/blog/apps/joplin.webp',
					alt: 'Interfaces de escritorio y móvil de Joplin mostrando libretas, etiquetas, lista de notas, lista de verificación, tabla e imágenes',
					caption:
						'Joplin en escritorio y móvil con libretas y etiquetas a la izquierda, lista de notas buscable y una nota con listas, tabla e imágenes adjuntas.',
					width: 1920,
					height: 1170,
				},
			},
			{
				id: 'quick-comparison',
				heading: 'Cómo se comparan las 7 alternativas a Joplin',
				paragraphs: [
					'Cada una de estas siete aplicaciones sustituye una faceta diferente de Joplin. Unas entregan carpetas Markdown legibles en disco, otras priorizan aplicaciones móviles pulidas con E2EE y algunas suman bases de datos completas o agentes de IA persistentes.',
				],
				table: {
					headers: ['Herramienta', 'Formato y E2EE', 'Ideal para'],
					rows: [
						[
							'Noura',
							'Carpeta .md simple (caché SQLite desechable); sincronización E2EE MIT autoalojada o alojada',
							'Espacio nativo en Rust bajo licencia MIT con Tareas, Proyectos, Calendario, Transcripción y Orbs',
						],
						[
							'Obsidian',
							'Carpeta .md simple; Obsidian Sync E2EE de pago (código cerrado)',
							'Usuarios avanzados que necesitan apps iOS/Android y más de 2000 plugins comunitarios',
						],
						[
							'Notesnook',
							'Base local cifrada; nube E2EE de conocimiento cero o servidor autoalojado',
							'Libretas abiertas en texto enriquecido con apps muy pulidas en iOS, Android y web',
						],
						[
							'Standard Notes',
							'Base cifrada; sincronización E2EE auditada (alojada o autoalojada)',
							'Archivos privados a largo plazo donde las auditorías de seguridad pesan más',
						],
						[
							'TriliumNext',
							'SQLite document.db; servidor de sincronización autoalojado (AGPL-3.0)',
							'Árboles jerárquicos profundos con clonación de notas e interfaz web gratuita',
						],
						[
							'Logseq',
							'Logseq OG (.md, mantenimiento) o Logseq DB (SQLite + Markdown Mirror)',
							'Quienes piensan en viñetas diarias con enlaces bidireccionales por bloques y superetiquetas',
						],
						[
							'Anytype',
							'Almacén local cifrado de objetos; P2P + respaldo E2EE o any-sync autoalojado',
							'Objetos y relaciones estilo Notion primero en local para escritorio y móvil',
						],
					],
				},
			},
			{
				id: 'noura',
				heading:
					'1. Noura: carpetas Markdown simples, velocidad nativa en Rust y Orbs integrados',
				paragraphs: [
					'Noura es un espacio de trabajo de escritorio bajo licencia MIT escrito en Rust con egui para macOS, Windows y Linux. Cada nota, tarea, ficha de proyecto, evento de calendario, transcripción de reunión y chat de IA vive como un archivo Markdown normal dentro de una carpeta corriente en tu disco. Un archivo local index.sqlite acelera la búsqueda de texto completo, y puedes borrarlo cuando quieras sin perder nada porque Noura reconstruye exactamente el mismo estado desde tus archivos.',
					'La sincronización es opcional y cifra de extremo a extremo antes de que un solo byte salga de tu dispositivo. Como el servidor oficial de sincronización también es código abierto MIT, puedes autoalojarlo en un VPS pequeño con SQLite o escalarlo a PostgreSQL y S3 sin costo de software. Si prefieres sincronización E2EE alojada, los planes parten de Gratis (100 MB, 1 espacio, hasta 4 miembros), seguido de Standard ($4/mes anual o $5 mensual para 1 GB) y Plus ($8/mes anual o $10 mensual para 10 GB).',
					'Donde Joplin se queda en notas con casillas, Noura incluye plugins WebAssembly oficiales que activas por carpeta: Tareas (Hoy, Próximos 7 días, Todas y Mis listas), Proyectos (Tablero, Lista y Archivos), Calendario (mes, semana y día con tareas fechadas) y Dictado y Transcripción de reuniones locales sin conexión. Cada plugin corre en la misma interfaz aislada disponible para desarrolladores externos y escribe Markdown simple en tu carpeta.',
					'En 2026, los flujos de IA dejaron atrás los simples paneles de chat para pasar a agentes persistentes: herramientas locales como OpenClaw, o Claude Duet, Grok Bot, Meta Muse y Manus corriendo en máquinas virtuales en la nube. Las máquinas virtuales alojadas conllevan un riesgo real de custodia (Manus tuvo que borrar meses de datos de usuarios durante su cierre en Meta en 2026). Noura integra agentes persistentes llamados Orbs directamente en tu espacio local. Cada Orb sigue instrucciones en Markdown simple y escribe memoria persistente en Markdown en tu carpeta, admite horarios y disparadores, aplica Grants acotados y la Regla de Dos contra inyecciones de prompts, y se conecta a claves API BYOK, ChatGPT Plus/Pro o modelos locales Ollama.',
				],
				bullets: [
					'Ventajas: carpetas .md legibles reales (sin nombres UUID), interfaz nativa rápida en Rust, cliente y servidor E2EE bajo MIT, Tareas, Proyectos, Calendario, Transcripción sin conexión y Orbs integrados.',
					'Inconvenientes: hoy solo escritorio en macOS, Windows y Linux (apps móviles en la hoja de ruta), sin recortador web integrado todavía y un catálogo de plugins de terceros más pequeño que Obsidian o Joplin.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Aplicación de escritorio de Noura mostrando vistas nativas de Tareas (Hoy, Próximos 7 días, Todas, Mis listas) respaldadas por archivos Markdown simples',
					caption:
						'Tareas de Noura llega como plugin WebAssembly integrado con vistas de Hoy, Próximos 7 días, Todas y Mis listas guardadas en Markdown simple dentro de tu carpeta.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'obsidian',
				heading:
					'2. Obsidian: bóveda Markdown simple con el mayor catálogo de plugins',
				paragraphs: [
					'Obsidian es el destino más habitual para usuarios de Joplin que quieren archivos .md reales en disco junto con apps móviles desde el primer día. Abres cualquier carpeta como bóveda, editas notas en cualquier editor externo, sincronizas con Git o Syncthing si prefieres, o pagas Obsidian Sync para sincronización cifrada de extremo a extremo en macOS, Windows, Linux, iOS y Android.',
					'Su catálogo comunitario de más de 2000 plugins cubre casi cualquier necesidad, desde tablas Dataview y tableros Kanban hasta repetición espaciada y recortes web con el Obsidian Web Clipper oficial. Esa flexibilidad tiene concesiones reales si elegiste Joplin por principios de código abierto o tareas ligeras integradas.',
				],
				bullets: [
					'Ventajas: archivos Markdown legibles, apps maduras en iOS y Android, recortador web oficial, catálogo inmenso de plugins y buenas herramientas de enlaces inversos y grafo.',
					'Inconvenientes: app de escritorio y servidor Sync de código cerrado, consumo de memoria de Electron, sincronización oficial de pago sin servidor autoalojado, y tareas o calendarios dependientes de plugins comunitarios y emojis en línea.',
				],
				figure: {
					src: '/blog/apps/obsidian.webp',
					alt: 'Interfaz de escritorio de Obsidian en modo oscuro con árbol de archivos, nota Markdown, vista de grafo y menciones enlazadas',
					caption:
						'Obsidian en modo oscuro con barra lateral de archivos y etiquetas, nota Markdown abierta junto al grafo y paneles de esquema y enlaces inversos a la derecha.',
					width: 1920,
					height: 1018,
				},
			},
			{
				id: 'notesnook',
				heading:
					'3. Notesnook: notas abiertas en texto enriquecido con E2EE y grandes apps móviles',
				paragraphs: [
					'Si te gustaba Joplin por su privacidad abierta y el modelo de libretas más que por tener archivos de texto sueltos en disco, Notesnook se siente como un sustituto más limpio y actual. Su interfaz recuerda a Evernote con libretas anidadas, etiquetas, recordatorios, adjuntos cifrados y aplicaciones ágiles en escritorio, web, iOS y Android.',
					'Todo lleva cifrado de extremo a extremo por defecto, y Notesnook publica un servidor de sincronización abierto autoalojable mediante Docker si prefieres no pagar sus planes en la nube (Essential alrededor de $20/año, Pro cerca de $90/año). Igual que Joplin, Notesnook guarda tus notas en una base cifrada en lugar de una carpeta normal de archivos .md.',
				],
				bullets: [
					'Ventajas: código abierto, E2EE de conocimiento cero por defecto, apps móviles y web muy cuidadas, servidor Docker autoalojable y editor de texto enriquecido limpio.',
					'Inconvenientes: almacenamiento en base de datos en lugar de carpetas Markdown simples, el plan gratuito en la nube limita libretas y adjuntos, herramientas mínimas de proyectos o calendario y sin entorno local de agentes IA.',
				],
				figure: {
					src: '/blog/apps/notesnook.webp',
					alt: 'Interfaz en modo oscuro de Notesnook con libretas y etiquetas, lista de notas y una nota de texto enriquecido con lista de verificación y tabla',
					caption:
						'Notesnook en modo oscuro con tres paneles: libretas y etiquetas a la izquierda, resúmenes de notas al centro y editor enriquecido con listas y tabla.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'standard-notes',
				heading:
					'4. Standard Notes: notas con E2EE auditado pensadas para privacidad duradera',
				paragraphs: [
					'Standard Notes antepone las garantías de privacidad y la longevidad a las funciones de espacio de trabajo. Sus clientes y servidor de sincronización son código abierto, su cifrado ha pasado auditorías de seguridad independientes y su motor sincroniza de forma estable en escritorio, web, iOS y Android.',
					'El plan gratuito cubre notas cifradas en texto plano y dispositivos ilimitados, ideal para perfiles minimalistas. Desbloquear editores Markdown, texto enriquecido, carpetas anidadas y adjuntos exige planes de pago Productivity o Professional (aproximadamente $90 a $120 al año), salvo que montes tu propio servidor autoalojado con extensiones.',
				],
				bullets: [
					'Ventajas: E2EE auditado de forma independiente, cliente abierto y servidor autoalojable, sincronización confiable en web y móvil, y sólido historial en privacidad.',
					'Inconvenientes: notas dentro de una base cifrada en lugar de carpetas Markdown legibles, edición Markdown reservada a planes alojados caros y ausencia de tableros de proyectos, calendario o agentes.',
				],
				figure: {
					src: '/blog/apps/standard-notes.webp',
					alt: 'Interfaz de escritorio de tres paneles de Standard Notes con vistas, etiquetas anidadas, notas fijadas y editor Markdown',
					caption:
						'Diseño de escritorio de Standard Notes con vistas guardadas y etiquetas anidadas a la izquierda, notas fijadas y progreso de tareas al centro, y editor a la derecha.',
					width: 1074,
					height: 516,
				},
			},
			{
				id: 'triliumnext',
				heading:
					'5. TriliumNext: árboles jerárquicos profundos e interfaz web autoalojada gratis',
				paragraphs: [
					'TriliumNext (el sucesor comunitario oficial bajo AGPL-3.0 de Trilium Notes desde junio de 2025) atrae a usuarios de Joplin a los que las libretas planas se les quedaron pequeñas y buscan un árbol infinito. Permite clonar una nota en varias ramas, enfocar una subrama para concentrarte en un proyecto, escribir en CKEditor 5 WYSIWYG y llevar registros diarios con Day Notes bajo #calendarRoot.',
					'Autoalojar TriliumNext te da una interfaz completa en el navegador sin costo. Eso sí, hereda la misma crítica de almacenamiento que Joplin: todo vive dentro de un único archivo SQLite (document.db). Las versiones de cliente y servidor van atadas al sincronizar, las tareas exigen plantillas y scripts en JavaScript, y el soporte móvil sigue siendo limitado (una app Android en Capacitor sin sincronización en segundo plano y sin app oficial para iOS).',
				],
				bullets: [
					'Ventajas: código abierto AGPL-3.0, jerarquía infinita con clonación y enfoque de ramas, edición rica en CKEditor 5 e interfaz web autoalojada gratuita.',
					'Inconvenientes: todo vive dentro del SQLite document.db, sincronización acoplada por versión, interfaz utilitaria, sincronización móvil débil sin app oficial de iOS y sin gestor nativo de tareas o proyectos.',
				],
				figure: {
					src: '/blog/apps/trilium.webp',
					alt: 'Interfaz de escritorio de TriliumNext con el árbol jerárquico de notas, editor enriquecido, tabla de contenidos y vista móvil',
					caption:
						'Interfaz de escritorio de TriliumNext con árbol plegable de notas, editor de texto enriquecido, tabla de contenidos a la derecha y diseño web móvil.',
					width: 1920,
					height: 1315,
				},
			},
			{
				id: 'logseq',
				heading:
					'6. Logseq: editor de esquemas abierto tras su división de julio de 2026',
				paragraphs: [
					'Logseq ganó reputación con diarios, esquemas de viñetas y enlaces bidireccionales por bloques sobre archivos Markdown locales. Para quienes piensan en listas anidadas y menciones enlazadas en vez de las carpetas de libretas de Joplin, ofrece una forma rápida de capturar notas de reuniones e investigación.',
					'Conviene entender la división de arquitectura de julio de 2026 antes de migrar. Logseq ahora sigue dos vías: Logseq OG mantiene carpetas directas de Markdown y Org en disco, pero quedó en modo de mantenimiento sin nuevas funciones. El desarrollo activo pasó a Logseq DB, que guarda el grafo en SQLite para ofrecer superetiquetas, propiedades tipadas y sincronización más ágil, con un Markdown Mirror opcional que proyecta copias a disco en lugar de editar archivos .md directamente.',
				],
				bullets: [
					'Ventajas: código abierto AGPL, buen flujo de esquemas y diarios, referencias bidireccionales por bloque y propiedades tipadas en Logseq DB.',
					'Inconvenientes: Logseq OG está en mantenimiento mientras Logseq DB vuelve a SQLite; el formato de viñetas estorba en documentos largos y el acabado móvil y de sincronización aún va detrás de apps dedicadas.',
				],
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
				id: 'anytype',
				heading:
					'7. Anytype: espacio local de objetos con E2EE y sincronización P2P',
				paragraphs: [
					'Anytype combina cifrado de extremo a extremo local primero con objetos tipados, relaciones y vistas personalizadas al estilo Notion. Los dispositivos en la misma red local se sincronizan punto a punto sin ningún servidor, y el plan gratuito suma 100 MB de respaldo remoto cifrado en escritorio, iOS y Android. Quienes autoalojan también pueden desplegar la pila oficial any-sync en Docker.',
					'Si dejas Joplin expresamente para obtener archivos Markdown legibles en disco, Anytype no te dará eso. Guarda los objetos en un almacén local binario/SQLite que exige exportar para sacar Markdown, su cliente usa licencia de código visible y no código abierto OSI, y la pila autoalojada oficial requiere MongoDB, Redis y S3.',
				],
				bullets: [
					'Ventajas: buen E2EE local primero, sincronización P2P en red local gratuita más 100 MB de respaldo remoto cifrado, apps de escritorio y móvil, y objetos tipados completos.',
					'Inconvenientes: sin carpeta Markdown simple directa en disco, cliente con licencia de código visible, curva de aprendizaje más exigente que las libretas y pila autoalojada pesada con múltiples contenedores.',
				],
				figure: {
					src: '/blog/apps/anytype.webp',
					alt: 'Interfaz de escritorio de Anytype mostrando un conjunto en vista galería y una tarjeta de objeto abierta con propiedades tipadas y etiquetas',
					caption:
						'Anytype mostrando una vista de galería de un conjunto de plantas detrás de una página de objeto estructurada con relaciones tipadas y etiquetas.',
					width: 1878,
					height: 1048,
				},
			},
			{
				id: 'how-to-migrate-from-joplin',
				heading: 'Cómo sacar tus notas de Joplin limpiamente',
				paragraphs: [
					'No intentes copiar la carpeta de sincronización de Joplin desde Dropbox, Nextcloud o WebDAV hacia otra aplicación. Esos archivos llevan nombres UUID opacos y cabeceras internas de metadatos que solo Joplin entiende.',
					'En su lugar, abre Joplin en escritorio, elige Archivo > Exportar todo > MD - Markdown + Front Matter y selecciona una carpeta vacía de destino. Joplin recrea la jerarquía de tus libretas como subcarpetas normales, nombra cada archivo con el título de la nota, conserva fechas de creación y etiquetas en frontmatter YAML y coloca los adjuntos en una carpeta local _resources.',
					'Desde ahí, apunta Noura (u Obsidian) directamente a esa carpeta exportada. Noura abre los archivos Markdown en su sitio sin importarlos a una base oculta, deja las notas sin cambios idénticas byte por byte y te permite activar Tareas, Proyectos, Calendario, Transcripción u Orbs cuando los necesites.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Aplicación de escritorio de Noura mostrando un árbol de carpetas Markdown legibles junto a una nota abierta',
					caption:
						'Después de exportar desde Joplin como Markdown + Front Matter, Noura lee tus libretas como carpetas y archivos .md normales directamente en disco.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Elige Noura si quieres código abierto MIT, carpetas Markdown reales en disco, interfaz nativa rápida en Rust, sincronización E2EE autoalojada MIT, Tareas/Proyectos/Calendario/Transcripción integrados y Orbs locales.',
			'Elige Obsidian si las apps iOS/Android y más de 2000 plugins pesan más que el código abierto, o Notesnook y Standard Notes si prefieres apps móviles con E2EE auditado antes que archivos .md planos.',
			'Exporta siempre desde Joplin usando MD - Markdown + Front Matter en lugar de copiar su directorio de sincronización con nombres UUID.',
		],
		relatedLinks: [
			{
				label: 'Por qué SQLite es una caché desechable en Noura',
				href: '/es/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Autoaloja sincronización Markdown cifrada en un VPS de $5',
				href: '/es/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Aislar agentes de IA con la Regla de Dos',
				href: '/es/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question:
					'¿Por qué los archivos de sincronización de Joplin tienen nombres de letras y números aleatorios?',
				answer:
					'Joplin guarda tus notas activas en una base SQLite local y serializa cada nota, libreta, etiqueta y adjunto como un archivo plano con nombre UUID (como 1a2b3c4d...md) en tu destino de sincronización. Eso simplifica la gestión de conflictos para Joplin, pero impide navegar o editar directamente tus notas sincronizadas como un árbol legible de carpetas.',
			},
			{
				question:
					'¿Qué alternativa a Joplin combina carpetas Markdown simples con sincronización E2EE de código abierto?',
				answer:
					'Noura guarda cada nota, tarea, proyecto, evento de calendario y transcripción como archivos Markdown simples en una carpeta normal y publica tanto la app de escritorio en Rust como el servidor de sincronización cifrada bajo licencia MIT. Puedes autoalojar el servidor en SQLite o PostgreSQL, o usar planes alojados E2EE desde Gratis con 100 MB.',
			},
			{
				question:
					'¿Cuál es la mejor alternativa a Joplin si necesito apps para iOS y Android hoy mismo?',
				answer:
					'Elige Obsidian si quieres archivos Markdown simples en móvil con sincronización E2EE de pago, o Notesnook y Standard Notes si prefieres apps móviles abiertas con E2EE sin exigir archivos .md planos en disco. Hoy Noura ofrece apps nativas de escritorio para macOS, Windows y Linux, con clientes móviles en la hoja de ruta.',
			},
			{
				question:
					'¿Puedo seguir sincronizando con WebDAV o Dropbox sin pagar suscripción?',
				answer:
					'Con aplicaciones de carpetas simples como Noura u Obsidian puedes sincronizar localmente con Syncthing o Git, aunque los servicios de nube de terceros no aplican E2EE por sí solos. Noura ofrece un plan alojado E2EE gratuito de 100 MB y un servidor oficial MIT autoalojable gratis que corre en un VPS de $5.',
			},
			{
				question:
					'¿Cómo exporto mis notas de Joplin sin perder etiquetas ni estructura de carpetas?',
				answer:
					'En Joplin de escritorio, usa Archivo > Exportar todo > MD - Markdown + Front Matter. Eso conserva el árbol de libretas como carpetas, los títulos de notas, las etiquetas y las fechas en frontmatter YAML estándar que tanto Noura como Obsidian leen limpiamente.',
			},
		],
	},
};
