import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'best-obsidian-alternatives',
		title: '10 best Obsidian alternatives in 2026',
		metaTitle: '10 Best Obsidian Alternatives in 2026 (Open & Local) | Noura',
		description:
			'Compare the 10 best Obsidian alternatives in 2026 on open-source code, plain Markdown storage, free or self-hosted sync, built-in tasks, and AI agents.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '12 min read',
		author: 'Noura Team',
		lead: 'Obsidian earned its following by keeping notes as plain Markdown files on your drive. Even fans run into real walls after a few years: a closed-source app and sync backend, paid Sync with no free tier, rising Electron memory use, and plugin fatigue once you try to run tasks, calendars, and AI agents out of the same vault. Here are the 10 strongest Obsidian alternatives in 2026, compared on open-source licensing, file format, sync options, and day-to-day trade-offs.',
		heroVisual: {
			src: '/blog/best-obsidian-alternatives-en.webp',
			alt: 'Comparison overview of the 10 best Obsidian alternatives in 2026 across open-source licensing, Markdown storage, and sync',
			caption:
				'Only a handful of Obsidian alternatives keep plain Markdown files on disk; others trade loose files for SQLite trees, object graphs, or native Apple speed.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'quick-comparison',
				heading: 'The 10 best Obsidian alternatives at a glance',
				paragraphs: [
					'People rarely leave Obsidian because they dislike Markdown. They leave because they want open-source code, free or self-hosted encrypted sync, built-in task and calendar views without plugin maintenance, or a calmer native editor.',
					'Check the second column closely. Several popular alternatives are open source yet replace your plain .md folder with a SQLite database or JSON block store, which changes how easily Git, scripts, and external AI tools can touch your notes.',
				],
				table: {
					headers: ['Tool', 'Open source & format', 'Best for'],
					rows: [
						[
							'1. Noura',
							'MIT open source (client + sync server); plain .md folder on disk',
							'Native Rust speed, plain Markdown, built-in Tasks/Projects/Calendar/Transcription, and Orbs agents',
						],
						[
							'2. Logseq',
							'AGPL-3.0; SQLite DB (2.0 Beta) or maintenance-only .md (OG)',
							'Daily journalers and block outliners who think in nested bullet trees',
						],
						[
							'3. TriliumNext',
							'AGPL-3.0; single SQLite document.db file',
							'Self-hosters building an infinite hierarchical tree with note cloning and a Docker web UI',
						],
						[
							'4. Joplin',
							'AGPL-3.0; local SQLite + UUID-named encrypted sync blobs',
							'Evernote-style notebooks with free E2EE sync over WebDAV, Nextcloud, Dropbox, or OneDrive',
						],
						[
							'5. Anytype',
							'MIT sync protocol, source-available apps; local E2EE object graph',
							'Offline desktop and mobile users who want encrypted peer-to-peer sync and typed objects',
						],
						[
							'6. Capacities',
							'Closed source; cloud SaaS with local caching',
							'People tired of plugin tinkering who want clean object-based PKM across web and mobile',
						],
						[
							'7. Bear',
							'Closed source; local SQLite store with clean Markdown export',
							'Mac and iPhone writers who want a fast native Apple notebook with nested tags',
						],
						[
							'8. Craft',
							'Closed source; cloud-first block format with Markdown export',
							'Apple and Windows users sharing polished visual docs with clients or teams',
						],
						[
							'9. SiYuan',
							'AGPL-3.0; local JSON block files (Go backend)',
							'Self-hosters wanting block transclusion, SQL queries, flashcards, and no subscriptions',
						],
						[
							'10. Zettlr',
							'GPL-3.0; plain .md folder on disk',
							'Academics, students, and researchers using Zotero citations and Pandoc exports',
						],
					],
				},
			},
			{
				id: 'why-people-look-beyond-obsidian',
				heading: 'Why people look for an Obsidian alternative in 2026',
				paragraphs: [
					'Obsidian does one job very well: editing and linking Markdown notes inside a local folder across desktop and mobile. The trouble begins when you ask that folder to handle the rest of your workday.',
					'First, Obsidian is closed-source software. You own your Markdown files, yet you cannot audit the client code that reads them or self-host the official sync server. Official Obsidian Sync starts at $4 per month billed yearly (with no free tier), pushing budget-minded users toward Syncthing, Git mobile hacks, or iCloud conflict debugging.',
					'Second, plugin fatigue sets in fast. Turning an Obsidian vault into a daily task manager, Kanban board, calendar, voice recorder, and AI workspace means chaining together half a dozen community plugins, memorizing inline emoji syntax for due dates, and fixing broken layouts after updates. Add Chromium’s Electron memory footprint and the gap becomes obvious.',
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
				id: 'noura',
				heading: '1. Noura: MIT open source, plain Markdown files, built-in workflows, and Orbs',
				paragraphs: [
					'Noura keeps Obsidian’s best decision, storing everything as plain Markdown files in one ordinary folder on disk, and fixes the pieces that push people away. Both the native desktop app (written in Rust and egui for macOS, Windows, and Linux) and the official end-to-end encrypted sync server are open source under the MIT license. SQLite sits strictly outside your workspace as a disposable search cache that rebuilds from your files if deleted, and unchanged Markdown notes stay byte-for-byte identical.',
					'Instead of sending you to a plugin marketplace for everyday productivity, Noura ships its core tools as optional first-party WebAssembly plugins you can turn on or off per folder: Tasks (with Today, Next 7 days, All, and My lists views), Projects (Board, List, and Files), Calendar (month, week, and day views with dated tasks), and free offline Dictation and Meeting Transcription capturing microphone and system audio locally on your machine.',
					'Noura also answers the 2026 shift toward persistent AI agents without forcing you to bolt together external scripts. Many Obsidian users now juggle DIY local daemons like OpenClaw alongside their vault, or pay for cloud VM agents like Claude Duet, Grok Bot, Meta Muse, and Manus (which had to wipe months of user data during its 2026 Meta acquisition unwind). Noura builds long-running agents, called Orbs, directly inside your workspace folder. Each Orb stores plain Markdown instructions and persistent Markdown memory on disk, runs on schedules or triggers, checks signed capability Grants before acting, and enforces Rule of Two safety gating so a tainted web or shared-note read cannot silently exfiltrate your files. Orbs run with your own API keys in the OS keychain, ChatGPT Plus or Pro sign-in, or local Ollama models, while noura mcp exposes the same folder to Claude or Cursor.',
					'Hosted E2EE sync starts with a Free tier (100 MB, 1 workspace, up to 4 members), followed by Standard ($4/mo yearly or $5 monthly, up to 20 members) and Plus ($8/mo yearly or $10 monthly, up to 20 members). If you prefer paying zero forever, self-host the MIT sync server on SQLite or PostgreSQL.',
				],
				bullets: [
					'Strengths: MIT open-source Rust client and sync server, plain .md files compatible with existing vaults, native Tasks/Projects/Calendar, free offline meeting transcription, and built-in Orbs agents with Free 100 MB hosted sync or $0 self-hosting.',
					'Drawbacks: macOS, Windows, and Linux desktop only today (mobile clients are still on the roadmap), and a smaller third-party plugin library than Obsidian’s 2,000+ community plugins.',
					'Best for: Obsidian users who want plain Markdown files on disk, open-source code, faster native Rust performance, built-in tasks and transcription, and safe persistent agents.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop app showing a plain Markdown workspace folder tree alongside an open note',
					caption:
						'Point Noura at a copy of an existing Markdown folder to edit notes, manage tasks, and keep unchanged files byte-for-byte intact.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'logseq',
				heading: '2. Logseq: open-source block outliner after the July 2026 split',
				paragraphs: [
					'For years, Logseq was the default open-source answer for anyone who preferred Roam-style daily journals and bullet outlines over Obsidian’s page-centric editor. Licensed under AGPL-3.0, it lets you reference individual bullets across pages, annotate PDFs cleanly, and turn blocks into spaced-repetition flashcards.',
					'That story changed in July 2026 when Logseq split into two separate tracks. Logseq 2.0 Beta moves the entire graph into a SQLite database to power supertags, typed properties, and faster queries, while Logseq OG remains a maintenance-only Markdown app that will not receive the new database capabilities. If plain Markdown files on disk are non-negotiable for you, Logseq OG feels frozen in time; if you adopt Logseq 2.0 Beta, you trade away loose .md files.',
				],
				bullets: [
					'Strengths: AGPL-3.0 open source, natural daily journal flow, block-level references, and strong PDF annotation.',
					'Drawbacks: the July 2026 split strands plain Markdown in maintenance-only Logseq OG while Logseq 2.0 Beta moves to SQLite; long-form prose feels cramped inside nested bullets.',
					'Best for: outliners and daily journalers who prefer bullet graphs and are fine moving onto Logseq’s SQLite backend.',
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
				id: 'triliumnext',
				heading: '3. TriliumNext: open-source infinite tree with cloning and a web UI',
				paragraphs: [
					'TriliumNext (TriliumNext/Trilium, AGPL-3.0) took over as the official community-maintained successor to Trilium Notes in June 2025. Where Obsidian leans on flat folders and backlinks, TriliumNext excels at deep hierarchies. You can clone any note into multiple branches of the tree so one document lives cleanly under both a project and a reference topic without duplicating text. Built-in JavaScript scripting, relation maps, Excalidraw, and a self-hosted Docker web UI make it popular on home servers.',
					'The trade-offs are clear before you migrate. TriliumNext stores everything inside one SQLite file (document.db) rather than loose Markdown files you can open in VS Code or Vim. It has no native first-party task manager for daily work, and there is still no official iOS app.',
				],
				bullets: [
					'Strengths: AGPL-3.0 open source, infinite note tree with true cloning, built-in scripting, and a fast self-hosted Docker web interface.',
					'Drawbacks: single SQLite document.db instead of plain Markdown files, no native task manager, and no official iOS app.',
					'Best for: self-hosters who want a browser-accessible, deeply nested personal wiki.',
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
				id: 'joplin',
				heading: '4. Joplin: open-source notebooks with free encrypted sync everywhere',
				paragraphs: [
					'Joplin is an AGPL-3.0 offline-first notes app structured around notebooks and tags across macOS, Windows, Linux, iOS, and Android. Its strongest edge over Obsidian is sync freedom: Joplin includes built-in end-to-end encryption over Dropbox, OneDrive, WebDAV, Nextcloud, or S3 at zero subscription cost, alongside optional hosted Joplin Cloud.',
					'In practice, Joplin feels very different from a plain Markdown folder. It stores notes inside a local SQLite database and writes UUID-named sync blobs to your storage provider, so you cannot simply browse readable .md files in Finder or Git. Its Electron interface looks utilitarian compared to modern editors, and its to-do items are basic note checkboxes rather than a full task and calendar workflow.',
				],
				bullets: [
					'Strengths: AGPL-3.0 open source, reliable desktop and mobile apps, Web Clipper, and free E2EE sync across WebDAV, Nextcloud, Dropbox, and OneDrive.',
					'Drawbacks: SQLite storage with UUID-named sync blobs rather than clean Markdown folders, utilitarian Electron UI, and note-centric to-dos.',
					'Best for: former Evernote or Obsidian users who prioritize free encrypted cross-platform sync over browsing plain .md files on disk.',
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
				id: 'anytype',
				heading: '5. Anytype: local-first E2EE object graph for desktop and mobile',
				paragraphs: [
					'Anytype appeals to Obsidian users who want stronger built-in structure and mobile encrypted sync without stitching together Dataview queries. Notes, tasks, books, people, and projects are typed Objects linked through Relations and Sets, stored locally on your device and synced peer-to-peer over LAN or encrypted backup nodes (Free includes 100 MB; paid plans start around $4/mo yearly).',
					'Moving from Obsidian to Anytype means giving up plain Markdown files on disk for an encrypted internal object graph. The any-sync protocol is MIT licensed, while the client apps use a source-available license rather than OSI open source, and learning how Sets, Collections, and Relations interact takes patience.',
				],
				bullets: [
					'Strengths: local-first speed on desktop and mobile, built-in E2EE and LAN peer-to-peer sync, and structured typed objects with no plugin setup.',
					'Drawbacks: encrypted internal store instead of plain Markdown files, steep conceptual curve, and source-available client licensing.',
					'Best for: privacy-first users who want offline mobile sync and structured object views without writing Dataview queries.',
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
				id: 'capacities',
				heading: '6. Capacities: object-based PKM with zero plugin maintenance',
				paragraphs: [
					'Many Obsidian users spend more weekends tweaking CSS snippets and Dataview dashboards than writing. Capacities removes that temptation by giving you fixed, clean object types (Daily Notes, People, Books, Meetings, Weblinks) with strong typography and backlinks across desktop, web, and mobile.',
					'The trade-off is moving back to closed-source cloud SaaS. Capacities caches data locally for offline work, yet it does not give you an open folder of plain Markdown files or a self-hosted option. Its free Basic plan covers core notes well, while tasks, calendar integrations, queries, and AI sit on Pro ($9.99/mo yearly).',
				],
				bullets: [
					'Strengths: zero plugin setup, calm visual design, strong daily notes, and clean object linking across platforms.',
					'Drawbacks: closed-source cloud SaaS, no plain Markdown folder ownership, no self-hosting, and task workflows require a paid plan.',
					'Best for: burned-out Obsidian tinkerers who want structured PKM that looks finished on day one.',
				],
				figure: {
					src: '/blog/apps/capacities.webp',
					alt: 'Capacities desktop interface showing a daily note with object-type chips, agenda cards, and a calendar sidebar',
					caption:
						'Capacities daily note view with typed object shortcuts across the top, routine and agenda blocks in the center, and a calendar sidebar on the right.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'bear',
				heading: '7. Bear: fast native Apple Markdown writing app',
				paragraphs: [
					'If you use macOS and iOS exclusively and mainly want a fast, native Markdown writing app without Electron sluggishness, Bear is hard to fault. Nested hashtags organize notes cleanly without rigid folders, typography is crisp, tables and code blocks render inline, and Bear Pro ($3.99/mo or $39.99/yr, now including Bear Web) syncs through iCloud.',
					'Bear is closed source and stays inside Apple’s ecosystem with no Windows or Linux desktop app. It also stores notes in a local SQLite database rather than a plain folder of .md files on disk, and it has no plugin API, project boards, or built-in agent workflows.',
				],
				bullets: [
					'Strengths: genuine native Apple speed, pleasant Markdown editor, nested tag organization, and simple iCloud sync.',
					'Drawbacks: Apple-only, closed source, internal SQLite database instead of plain Markdown folders, and no plugins or project management.',
					'Best for: Mac and iPhone writers who want a calm Markdown notebook and never need Linux, Windows, or extensions.',
				],
				figure: {
					src: '/blog/apps/bear.webp',
					alt: 'Bear macOS interface showing a dark tag sidebar, note list with previews, and a clean Markdown editor',
					caption:
						'Bear on macOS with nested tags in the dark sidebar, rich note previews in the middle pane, and a Markdown editor supporting callouts, checklists, tables, and images.',
					width: 1920,
					height: 1403,
				},
			},
			{
				id: 'craft',
				heading: '8. Craft: polished native documents and client sharing',
				paragraphs: [
					'Craft focuses on turning notes into documents you actually want to send to someone else. Cards, nested subpages, clean typography, and one-click shareable web links feel native on macOS and iOS, alongside Windows and web support. Starter is free up to 1,500 blocks, and Plus runs around $6.40 to $8 per month billed yearly.',
					'Craft is a closed-source, cloud-first block editor rather than a local Markdown vault. You can export Markdown, yet you cannot treat your workspace as a folder of plain text files for Git, scripts, or local AI tools.',
				],
				bullets: [
					'Strengths: native Apple feel, attractive shareable documents, visual cards, and simple daily notes.',
					'Drawbacks: closed-source cloud block storage, no plain Markdown folder, no plugin ecosystem, and free tier block cap.',
					'Best for: consultants, designers, and solo founders who prioritize presentation and client-ready docs over local file ownership.',
				],
				figure: {
					src: '/blog/apps/craft.webp',
					alt: 'Craft desktop interface displaying a color-coded document card grid with Tasks, Calendar, and Folders in the sidebar',
					caption:
						'Craft on macOS in its All Docs card grid, with color-bordered notes beside sidebar links for Tasks, Calendar, Starred docs, and Folders.',
					width: 1920,
					height: 781,
				},
			},
			{
				id: 'siyuan',
				heading: '9. SiYuan: open-source block-based local-first PKM',
				paragraphs: [
					'SiYuan (AGPL-3.0) brings block-level transclusion, outline views, backlinks, PDF annotation, spaced-repetition flashcards, and SQL querying into a fast local-first app backed by a Go engine. Self-hosters can sync via Docker, S3, or WebDAV, and SiYuan’s official sync features use a one-time license payment rather than a recurring subscription.',
					'Unlike Obsidian or Noura, SiYuan saves every page as an internal JSON block file instead of plain Markdown on disk. Its dense multi-pane UI and deep settings menu also take real time to learn.',
				],
				bullets: [
					'Strengths: AGPL-3.0 open source, block references, built-in flashcards, SQL queries, and self-hosted sync with no monthly subscription.',
					'Drawbacks: stores JSON block files instead of plain .md files, busy interface, and a steeper learning curve.',
					'Best for: technical power users who want open-source block transclusion and self-hosted sync without ongoing fees.',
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
				id: 'zettlr',
				heading: '10. Zettlr: open-source plain-Markdown editor for academic writing',
				paragraphs: [
					'Zettlr is one of the few tools on this list besides Noura that works directly on a plain folder of .md files under an OSI open-source license (GPL-3.0). It runs free on macOS, Windows, and Linux with no account or telemetry, and adds Zotero and BibTeX citation lookup, CSL styles, project compilation, and Pandoc export to DOCX, PDF, and LaTeX.',
					'Because Zettlr is laser-focused on writing and academic publishing, it skips the broader workspace layer: there is no mobile app, no built-in sync service, no tasks or calendar views, and it still runs on Electron.',
				],
				bullets: [
					'Strengths: 100% free GPL-3.0 open source, plain Markdown folders on disk, native Zotero citations, and Pandoc export.',
					'Drawbacks: no mobile app, no built-in sync, no tasks/projects/calendar workflows, and Electron runtime.',
					'Best for: graduate students, researchers, and academic writers who want an open-source Markdown workbench tied to Zotero.',
				],
				figure: {
					src: '/blog/apps/zettlr.webp',
					alt: 'Zettlr desktop editor showing workspace folders, YAML frontmatter, an academic Markdown draft, and a references panel',
					caption:
						'Zettlr with workspace folders on the left, an academic draft with YAML frontmatter and citations in the center, and a bibliography sidebar on the right.',
					width: 1419,
					height: 906,
				},
			},
			{
				id: 'moving-your-vault',
				heading: 'Testing an Obsidian alternative without touching your live vault',
				paragraphs: [
					'If your Obsidian vault holds years of writing, never convert it in place on day one. Duplicate the folder first and open the copy in whatever tool you want to test.',
					'With plain-file tools like Noura or Zettlr, there is no import wizard to break links or duplicate attachments. Copy your folder, point Noura at it, switch on Tasks, Calendar, Transcription, or AI in Settings > Plugins, and test how your notes behave alongside real daily work. If you decide to stay in Obsidian, your original folder never changed.',
					'Choose based on your main pain point: pick Noura for MIT open-source code, Rust speed, plain Markdown files, built-in tasks and offline transcription, and sandboxed Orbs agents; pick Joplin for free encrypted mobile sync; pick TriliumNext for a self-hosted web tree; or pick Zettlr for academic citations on plain Markdown.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs running directly over plain Markdown notes inside a local workspace folder',
					caption:
						'Noura’s built-in AI chat and Orbs read and write plain Markdown files in your folder using BYOK API keys, ChatGPT Plus/Pro, or local Ollama models.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Only Noura and Zettlr on this list combine an OSI open-source license with plain .md files on disk (alongside maintenance-only Logseq OG); Joplin, TriliumNext, Logseq 2.0, Anytype, and SiYuan store notes in databases or JSON blocks.',
			'Noura solves Obsidian’s three biggest complaints at once: MIT open-source desktop client and sync server, native Rust Tasks/Projects/Calendar/Transcription without plugin fatigue, and sandboxed Orbs agents built into your folder.',
			'If mobile apps today are your top priority, Joplin (free E2EE sync), Anytype (offline object graph), Bear (Apple native), or staying on Obsidian remain practical options.',
		],
		relatedLinks: [
			{ label: 'Noura vs. Obsidian deep dive', href: '/blog/noura-vs-obsidian/' },
			{ label: 'Explore AI and Orbs', href: '/product/ai/' },
			{ label: 'How Orbs stay safe', href: '/product/orbs/' },
			{ label: 'Compare sync pricing', href: '/pricing/' },
		],
		faqs: [
			{
				question: 'Which Obsidian alternatives are truly open source and keep plain Markdown files?',
				answer:
					'Noura (MIT) and Zettlr (GPL-3.0) both keep your notes as ordinary .md files inside a standard folder on disk, alongside maintenance-only Logseq OG (AGPL-3.0). Other open-source options like TriliumNext, Joplin, Logseq 2.0 Beta, and SiYuan store notes inside SQLite databases or JSON block files.',
			},
			{
				question: 'Can I open my existing Obsidian vault directly in Noura?',
				answer:
					'Yes. Copy your vault folder to test safely, then open that folder in Noura. Noura reads standard Markdown notes directly, leaves unchanged files byte-for-byte identical through open and close, and stores its SQLite search index outside your workspace as a rebuildable cache.',
			},
			{
				question: 'Which Obsidian alternative offers free end-to-end encrypted sync?',
				answer:
					'Noura offers a Free hosted E2EE sync tier (100 MB, 1 workspace, up to 4 members) plus an official MIT sync server you can self-host for $0 on SQLite or PostgreSQL. Joplin also offers free E2EE sync over Dropbox, OneDrive, WebDAV, Nextcloud, or S3, and Anytype includes a free 100 MB encrypted tier.',
			},
			{
				question: 'What happened to Logseq Markdown files in 2026?',
				answer:
					'In July 2026, Logseq split into Logseq 2.0 Beta, which uses a SQLite database for supertags and typed properties, and Logseq OG, which keeps plain Markdown files but moved into maintenance-only mode without new database features.',
			},
			{
				question: 'How does Noura handle AI agents compared to Obsidian plugins or OpenClaw?',
				answer:
					'Instead of wiring community plugins or running a separate local daemon like OpenClaw, Noura includes persistent Orbs agents inside your workspace folder. Each Orb keeps Markdown instructions and memory on disk, runs under signed capability Grants and Rule of Two safety gating, and connects to BYOK API keys, ChatGPT Plus/Pro, or local Ollama models.',
			},
		],
	},
	fr: {
		slug: 'best-obsidian-alternatives',
		title: 'Les 10 meilleures alternatives à Obsidian en 2026',
		metaTitle: '10 meilleures alternatives à Obsidian en 2026 | Noura',
		description:
			'Comparez les 10 meilleures alternatives à Obsidian en 2026 : code libre, fichiers Markdown, synchronisation gratuite, tâches intégrées et agents IA.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '12 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Obsidian s’est imposé en gardant vos notes en fichiers Markdown simples sur votre disque. Même ses fidèles finissent pourtant par rencontrer les mêmes irritants : application et serveur de synchronisation à code fermé, Obsidian Sync payant sans offre gratuite, mémoire Electron qui grimpe et fatigue des extensions dès qu’on veut gérer tâches, calendrier et agents IA dans le même coffre. Voici les 10 meilleures alternatives à Obsidian en 2026, comparées sur la licence, le format de fichiers, la synchronisation et leurs vrais compromis.',
		heroVisual: {
			src: '/blog/best-obsidian-alternatives-fr.webp',
			alt: 'Comparatif visuel des 10 meilleures alternatives à Obsidian en 2026 selon le code libre, le Markdown local et la synchronisation',
			caption:
				'Seules quelques alternatives à Obsidian gardent vraiment des fichiers Markdown plats sur disque ; d’autres optent pour SQLite, des objets chiffrés ou la vitesse native sur Apple.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'quick-comparison',
				heading: 'Les 10 alternatives à Obsidian en un coup d’œil',
				paragraphs: [
					'On quitte rarement Obsidian parce qu’on n’aime plus le Markdown. On cherche plutôt un code libre vérifiable, une synchronisation chiffrée gratuite ou auto-hébergée, des tâches et un calendrier natifs sans bricolage d’extensions, ou un éditeur plus léger.',
					'Regardez bien la deuxième colonne. Plusieurs outils libres remplacent le dossier de fichiers .md par une base SQLite ou des blocs JSON, ce qui change directement la compatibilité avec Git, vos scripts et vos agents IA locaux.',
				],
				table: {
					headers: ['Outil', 'Code libre et format', 'Idéal pour'],
					rows: [
						[
							'1. Noura',
							'Libre MIT (client + serveur) ; dossier de fichiers .md sur disque',
							'Vitesse Rust native, Markdown plat, Tâches/Projets/Calendrier/Transcription intégrés et agents Orbs',
						],
						[
							'2. Logseq',
							'AGPL-3.0 ; base SQLite (2.0 Beta) ou .md en maintenance (OG)',
							'Journaux quotidiens et plans par listes imbriquées',
						],
						[
							'3. TriliumNext',
							'AGPL-3.0 ; fichier SQLite unique document.db',
							'Auto-hébergement d’un arbre hiérarchique infini avec clonage de notes et interface web Docker',
						],
						[
							'4. Joplin',
							'AGPL-3.0 ; SQLite local + objets chiffrés nommés par UUID',
							'Carnets à la Evernote avec synchro E2EE gratuite sur WebDAV, Nextcloud, Dropbox ou OneDrive',
						],
						[
							'5. Anytype',
							'Protocole MIT, apps à code source visible ; graphe d’objets E2EE',
							'Synchro mobile chiffrée hors ligne et organisation par objets typés',
						],
						[
							'6. Capacities',
							'Code fermé ; SaaS infonuagique avec cache local',
							'Gestion des connaissances par objets sans aucune extension à maintenir',
						],
						[
							'7. Bear',
							'Code fermé ; base SQLite locale avec export Markdown propre',
							'Écriture rapide native sur Mac et iPhone avec étiquettes imbriquées',
						],
						[
							'8. Craft',
							'Code fermé ; blocs infonuagiques avec export Markdown',
							'Documents visuels soignés à partager avec des clients sur Apple et Windows',
						],
						[
							'9. SiYuan',
							'AGPL-3.0 ; fichiers de blocs JSON locaux (moteur Go)',
							'Auto-hébergement avec références de blocs, requêtes SQL et fiches de révision sans abonnement',
						],
						[
							'10. Zettlr',
							'GPL-3.0 ; dossier de fichiers .md sur disque',
							'Chercheurs et étudiants travaillant avec citations Zotero et export Pandoc',
						],
					],
				},
			},
			{
				id: 'why-people-look-beyond-obsidian',
				heading: 'Pourquoi chercher une alternative à Obsidian en 2026',
				paragraphs: [
					'Obsidian fait très bien son métier de départ : écrire et relier des notes Markdown dans un dossier local sur ordinateur et mobile. Les limites arrivent quand ce dossier doit porter le reste de votre journée.',
					'D’abord, Obsidian reste un logiciel propriétaire à code fermé. Vos fichiers vous appartiennent, mais impossible d’auditer l’application qui les ouvre ou d’auto-héberger le serveur officiel. Obsidian Sync démarre à 4 $/mois annuel sans offre gratuite, ce qui pousse beaucoup d’utilisateurs vers Syncthing, Git sur téléphone ou les conflits iCloud.',
					'Ensuite vient la fatigue des extensions. Transformer un coffre Obsidian en gestionnaire de tâches, tableau Kanban, agenda, enregistreur vocal et espace IA oblige à empiler des modules communautaires, apprendre des émojis de dates dans le texte et réparer des vues après les mises à jour. Ajoutez la consommation mémoire d’Electron, et le besoin d’un outil plus cohérent devient évident.',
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
				id: 'noura',
				heading: '1. Noura : licence MIT, fichiers Markdown simples, outils natifs et Orbs',
				paragraphs: [
					'Noura reprend la meilleure idée d’Obsidian, garder tout en fichiers Markdown ordinaires dans un dossier sur votre disque, et corrige ce qui finit par lasser. L’application de bureau native (écrite en Rust et egui pour macOS, Windows et Linux) et le serveur officiel de synchronisation chiffrée de bout en bout sont tous deux libres sous licence MIT. SQLite reste hors de votre dossier comme cache de recherche jetable reconstruit depuis le disque s’il disparaît, et les notes intactes demeurent identiques octet pour octet.',
					'Plutôt que de vous renvoyer vers une boutique d’extensions pour le quotidien, Noura inclut ses outils en extensions WebAssembly officielles activables par dossier : Tâches (vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes), Projets (Tableau, Liste et Fichiers), Calendrier (mois, semaine et jour reliés aux tâches datées), plus la Dictée et la Transcription de réunions hors ligne qui captent gratuitement micro et audio système sur votre poste.',
					'Noura répond aussi à l’essor des agents IA persistants en 2026 sans vous obliger à bricoler des scripts à côté. Beaucoup d’utilisateurs d’Obsidian font tourner un démon local comme OpenClaw en marge de leur coffre, ou paient pour des agents sur machines virtuelles dans le nuage comme Claude Duet, Grok Bot, Meta Muse ou Manus (qui a dû effacer des mois de données utilisateurs lors du dénouement de son rachat par Meta en 2026). Noura intègre ces agents durables, les Orbs, dans votre dossier Markdown. Chaque Orb garde ses consignes et sa mémoire durable en Markdown sur disque, tourne sur horaire ou déclencheur, vérifie des permissions signées (Grants) et applique la règle des deux (Rule of Two) pour empêcher qu’une lecture web ou partagée puisse exfiltrer vos notes. Les Orbs fonctionnent avec vos clés API dans le trousseau du système, votre compte ChatGPT Plus ou Pro, ou Ollama en local, et noura mcp ouvre le même dossier à Claude ou Cursor.',
					'La synchronisation hébergée chiffrée démarre avec un forfait Gratuit (100 Mo, 1 espace, jusqu’à 4 membres), puis Standard (4 $/mois annuel ou 5 $/mois, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois, jusqu’à 20 membres). Pour ne rien payer du tout, auto-hébergez le serveur MIT sur SQLite ou PostgreSQL.',
				],
				bullets: [
					'Points forts : client Rust et serveur de synchro MIT, fichiers .md compatibles avec un coffre existant, Tâches/Projets/Calendrier natifs, transcription de réunions locale gratuite, agents Orbs intégrés et synchro gratuite 100 Mo ou auto-hébergée à 0 $.',
					'Limites : bureau uniquement pour l’instant sur macOS, Windows et Linux (les apps mobiles sont sur la feuille de route) et catalogue d’extensions tierces plus jeune que les 2 000 modules d’Obsidian.',
					'Idéal pour : les utilisateurs d’Obsidian qui veulent des fichiers Markdown sur disque, du code libre, la vitesse de Rust, des tâches et transcriptions intégrées et des agents persistants sécurisés.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'L’application de bureau Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte',
					caption:
						'Ouvrez une copie de votre dossier Markdown dans Noura pour éditer vos notes, gérer vos tâches et garder chaque fichier intact.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'logseq',
				heading: '2. Logseq : l’éditeur de plans libre après la scission de juillet 2026',
				paragraphs: [
					'Pendant des années, Logseq a été le choix open source évident pour ceux qui préfèrent les journaux quotidiens et les listes à puces façon Roam à l’éditeur par pages d’Obsidian. Sous licence AGPL-3.0, il permet de référencer chaque bloc entre pages, d’annoter des PDF et de transformer des notes en fiches de révision.',
					'En juillet 2026, Logseq s’est scindé en deux branches distinctes. Logseq 2.0 Beta bascule le graphe dans une base SQLite pour gérer les supertags, les propriétés typées et des requêtes rapides, tandis que Logseq OG garde le mode Markdown plat mais passe en maintenance uniquement, sans nouvelles fonctions. Si vous tenez aux fichiers .md ordinaires, Logseq OG n’évolue plus ; si vous passez à Logseq 2.0 Beta, vous quittez les fichiers plats.',
				],
				bullets: [
					'Points forts : libre AGPL-3.0, journal quotidien direct, références par bloc et bonnes annotations PDF.',
					'Limites : la scission de juillet 2026 fige le Markdown dans Logseq OG tandis que Logseq 2.0 Beta passe sur SQLite ; moins adapté aux longs textes continus.',
					'Idéal pour : les amateurs de plans hiérarchiques et de journaux quotidiens prêts à adopter la base SQLite de Logseq.',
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
				id: 'triliumnext',
				heading: '3. TriliumNext : arbre infini open source avec clonage et accès web',
				paragraphs: [
					'TriliumNext (TriliumNext/Trilium, AGPL-3.0) a pris la relève officielle de Trilium Notes en juin 2025. Là où Obsidian mise sur des dossiers simples et des liens internes, TriliumNext brille dans les hiérarchies profondes : une même note peut être clonée dans plusieurs branches sans dupliquer son contenu. Scripts JavaScript intégrés, cartes de relations, Excalidraw et interface web Docker en font un favori de l’auto-hébergement.',
					'Les compromis sont nets avant de migrer. TriliumNext stocke tout dans un seul fichier SQLite (document.db) plutôt qu’en fichiers Markdown ouverts dans VS Code ou Vim. Il n’a pas de gestionnaire de tâches natif pour le quotidien, ni d’application iOS officielle.',
				],
				bullets: [
					'Points forts : libre AGPL-3.0, arbre de notes infini avec clonage, scripts intégrés et interface web Docker rapide.',
					'Limites : base unique SQLite document.db au lieu de fichiers Markdown, pas de gestionnaire de tâches natif et pas d’application iOS officielle.',
					'Idéal pour : les amateurs d’auto-hébergement qui veulent un wiki personnel hiérarchique accessible dans tout navigateur.',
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
				id: 'joplin',
				heading: '4. Joplin : carnets open source et synchro chiffrée gratuite partout',
				paragraphs: [
					'Joplin est une application de notes hors ligne sous licence AGPL-3.0 organisée en carnets et étiquettes sur macOS, Windows, Linux, iOS et Android. Son principal avantage sur Obsidian tient à la synchronisation : Joplin offre un chiffrement de bout en bout gratuit sur Dropbox, OneDrive, WebDAV, Nextcloud ou S3, en plus de son service payant optionnel Joplin Cloud.',
					'À l’usage, Joplin reste loin d’un dossier Markdown classique. Il enregistre les notes dans une base SQLite locale et synchronise des fichiers nommés par UUID, impossibles à parcourir tels quels dans le Finder ou Git. Son interface Electron paraît austère, et ses tâches restent de simples cases à cocher liées aux notes.',
				],
				bullets: [
					'Points forts : libre AGPL-3.0, applications bureau et mobile fiables, capture web et synchro E2EE gratuite sur WebDAV, Nextcloud, Dropbox ou OneDrive.',
					'Limites : SQLite et fichiers de synchro UUID au lieu d’un dossier Markdown lisible, interface Electron utilitaire et tâches sommaires.',
					'Idéal pour : les anciens utilisateurs d’Evernote ou d’Obsidian qui veulent avant tout une synchro mobile chiffrée gratuite.',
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
				id: 'anytype',
				heading: '5. Anytype : graphe d’objets local et chiffré sur bureau et mobile',
				paragraphs: [
					'Anytype attire les utilisateurs d’Obsidian qui veulent une structure typée et une synchronisation mobile chiffrée sans écrire de requêtes Dataview. Notes, tâches, livres, contacts et projets deviennent des objets liés par des relations et des ensembles, stockés en local et synchronisés en pair à pair sur réseau local ou via des nœuds chiffrés (100 Mo gratuits, forfaits dès 4 $/mois annuel).',
					'Passer d’Obsidian à Anytype implique toutefois de quitter les fichiers Markdown ordinaires pour une base interne chiffrée. Le protocole any-sync est sous licence MIT, mais les applications clientes restent à code source visible (non open source OSI) et la prise en main des Ensembles, Collections et Relations demande du temps.',
				],
				bullets: [
					'Points forts : vitesse hors ligne sur bureau et mobile, chiffrement de bout en bout et synchro LAN intégrés, objets typés prêts à l’emploi.',
					'Limites : stockage interne chiffré plutôt que fichiers Markdown, courbe d’apprentissage marquée et licence cliente restreinte.',
					'Idéal pour : les personnes soucieuses de confidentialité qui veulent la synchro mobile chiffrée et des vues structurées sans Dataview.',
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
				id: 'capacities',
				heading: '6. Capacities : gestion des connaissances par objets sans extensions',
				paragraphs: [
					'Beaucoup d’utilisateurs d’Obsidian finissent par passer leurs fins de semaine à régler des thèmes CSS et des tableaux Dataview plutôt qu’à écrire. Capacities coupe court à cette dérive avec des types d’objets propres dès l’ouverture (Notes quotidiennes, Personnes, Livres, Réunions, Liens) sur bureau, web et mobile.',
					'En échange, vous revenez vers un SaaS infonuagique fermé. Capacities garde un cache local hors ligne, sans offrir de dossier Markdown ouvert ni d’auto-hébergement. L’offre gratuite couvre bien les notes, mais tâches, agenda, requêtes et IA exigent le forfait Pro (9,99 $/mois annuel).',
				],
				bullets: [
					'Points forts : aucune extension à entretenir, design soigné, notes quotidiennes bien pensées et liens par objets clairs.',
					'Limites : SaaS fermé, pas de dossier Markdown sur disque, pas d’auto-hébergement et tâches payantes.',
					'Idéal pour : les anciens bricoleurs d’Obsidian qui veulent un espace structuré prêt dès le premier jour.',
				],
				figure: {
					src: '/blog/apps/capacities.webp',
					alt: 'Interface bureau de Capacities montrant une note quotidienne avec raccourcis d’objets, cartes d’agenda et calendrier',
					caption:
						'Note quotidienne dans Capacities avec raccourcis par type d’objet en haut, cartes de routine et d’agenda au centre, et calendrier latéral à droite.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'bear',
				heading: '7. Bear : l’éditeur Markdown natif et rapide sur Apple',
				paragraphs: [
					'Si vous travaillez uniquement sur Mac et iPhone et cherchez un éditeur Markdown rapide sans lourdeur Electron, Bear fait figure de référence. Les étiquettes imbriquées remplacent les dossiers rigides, la typographie est nette, les tableaux s’affichent proprement et Bear Pro (3,99 $/mois ou 39,99 $/an, avec Bear Web inclus) synchronise via iCloud.',
					'Bear reste cependant fermé et limité à l’écosystème Apple, sans version Windows ni Linux. Il stocke aussi vos notes dans une base SQLite locale plutôt que dans un dossier de fichiers .md, sans API d’extensions ni tableaux de projets.',
				],
				bullets: [
					'Points forts : vraie vitesse native sur Apple, éditeur Markdown agréable, étiquettes imbriquées et synchro iCloud simple.',
					'Limites : uniquement sur Apple, code fermé, base SQLite interne au lieu de fichiers Markdown et aucune extension.',
					'Idéal pour : les rédacteurs Mac et iPhone qui veulent un carnet Markdown calme sans besoin multiplateforme.',
				],
				figure: {
					src: '/blog/apps/bear.webp',
					alt: 'Interface macOS de Bear montrant une barre latérale d’étiquettes sombre, des aperçus de notes et un éditeur Markdown',
					caption:
						'Bear sur macOS avec étiquettes imbriquées dans la barre sombre, aperçus enrichis au centre et éditeur Markdown avec encadré, cases à cocher, tableau et image.',
					width: 1920,
					height: 1403,
				},
			},
			{
				id: 'craft',
				heading: '8. Craft : documents natifs soignés et partage client',
				paragraphs: [
					'Craft vise les notes destinées à être lues par d’autres. Cartes visuelles, sous-pages imbriquées, mise en page propre et liens web partagés en un clic tournent nativement sur macOS et iOS, avec des versions Windows et web. L’offre Starter est gratuite jusqu’à 1 500 blocs et Plus coûte environ 6,40 à 8 $/mois en annuel.',
					'Craft demeure un éditeur de blocs fermé centré sur le nuage. L’export Markdown existe, mais vous ne pouvez pas traiter votre espace comme un dossier de fichiers texte pour Git, vos scripts ou vos outils d’IA locaux.',
				],
				bullets: [
					'Points forts : finition native sur Apple, documents partageables propres, cartes visuelles et notes quotidiennes simples.',
					'Limites : format de blocs fermé dans le nuage, pas de dossier Markdown local, pas d’extensions et plafond de blocs en gratuit.',
					'Idéal pour : les consultants, designers et indépendants qui privilégient la présentation partagée.',
				],
				figure: {
					src: '/blog/apps/craft.webp',
					alt: 'Interface bureau de Craft affichant une grille de cartes colorées avec Tâches, Calendrier et Dossiers',
					caption:
						'Craft sur macOS en vue grille de documents colorés, à côté d’une barre latérale regroupant Tâches, Calendrier, Favoris et Dossiers.',
					width: 1920,
					height: 781,
				},
			},
			{
				id: 'siyuan',
				heading: '9. SiYuan : gestionnaire de connaissances local par blocs open source',
				paragraphs: [
					'SiYuan (AGPL-3.0) réunit transclusion par bloc, plans, liens retours, annotations PDF, répétition espacée et requêtes SQL dans une application locale appuyée sur un moteur Go rapide. L’auto-hébergement fonctionne via Docker, S3 ou WebDAV, et les options officielles de synchro passent par un paiement unique sans abonnement mensuel.',
					'Contrairement à Obsidian ou Noura, SiYuan range chaque page dans des fichiers de blocs JSON internes au lieu de fichiers Markdown plats sur disque. Son interface dense demande aussi un temps d’adaptation.',
				],
				bullets: [
					'Points forts : libre AGPL-3.0, références de blocs, fiches de révision, requêtes SQL et synchro auto-hébergée sans abonnement.',
					'Limites : fichiers JSON internes au lieu de fichiers .md ordinaires, interface chargée et prise en main exigeante.',
					'Idéal pour : les utilisateurs techniques en auto-hébergement qui veulent la transclusion par bloc sans frais récurrents.',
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
				id: 'zettlr',
				heading: '10. Zettlr : éditeur Markdown libre dédié à la recherche',
				paragraphs: [
					'Zettlr fait partie des très rares alternatives de cette liste, avec Noura, à travailler directement sur un dossier ordinaire de fichiers .md sous licence libre OSI (GPL-3.0). Gratuit sur macOS, Windows et Linux sans compte ni télémétrie, il intègre Zotero et BibTeX, les styles CSL et l’export Pandoc vers DOCX, PDF et LaTeX.',
					'Très ciblé sur la rédaction académique, Zettlr laisse volontairement de côté le reste de l’espace de travail : pas d’application mobile, pas de synchronisation intégrée, pas de tâches ni de calendrier, et une base Electron.',
				],
				bullets: [
					'Points forts : 100 % gratuit sous GPL-3.0, dossiers Markdown ordinaires sur disque, citations Zotero natives et export Pandoc.',
					'Limites : pas d’application mobile, pas de synchro intégrée, pas de gestion de tâches ni de calendrier, moteur Electron.',
					'Idéal pour : les chercheurs, doctorants et étudiants qui veulent un éditeur Markdown libre relié à Zotero.',
				],
				figure: {
					src: '/blog/apps/zettlr.webp',
					alt: 'Éditeur bureau Zettlr montrant dossiers, en-tête YAML, brouillon académique Markdown et panneau de références',
					caption:
						'Zettlr avec dossiers à gauche, brouillon académique doté d’un en-tête YAML et de citations au centre, et panneau de références à droite.',
					width: 1419,
					height: 906,
				},
			},
			{
				id: 'moving-your-vault',
				heading: 'Tester une alternative sans toucher à votre coffre Obsidian',
				paragraphs: [
					'Si votre coffre Obsidian rassemble des années de travail, ne le convertissez jamais sur place le premier jour. Dupliquez d’abord le dossier et ouvrez la copie dans l’application que vous voulez essayer.',
					'Avec des outils basés sur de vrais fichiers comme Noura ou Zettlr, aucun assistant d’import ne risque de casser vos liens ou vos pièces jointes. Copiez le dossier, ouvrez-le dans Noura, activez Tâches, Calendrier, Transcription ou IA dans Réglages > Extensions et jugez sur une semaine de travail réel. Si vous choisissez de rester sur Obsidian, votre dossier d’origine n’a pas bougé.',
					'Tranchez selon votre irritant principal : Noura pour la licence MIT, la vitesse de Rust, les fichiers Markdown simples, les tâches et la transcription locales et les agents Orbs ; Joplin pour la synchro mobile chiffrée gratuite ; TriliumNext pour un arbre web auto-hébergé ; ou Zettlr pour les citations académiques en Markdown.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Le chat IA et les Orbs de Noura travaillant directement sur les notes Markdown d’un dossier local',
					caption:
						'Le chat IA et les Orbs intégrés de Noura lisent et écrivent les fichiers Markdown de votre dossier avec vos clés API, ChatGPT Plus/Pro ou Ollama en local.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Dans cette liste, seuls Noura et Zettlr combinent licence libre OSI et fichiers .md plats sur disque (avec Logseq OG en maintenance) ; Joplin, TriliumNext, Logseq 2.0, Anytype et SiYuan passent par une base ou des blocs JSON.',
			'Noura répond d’un coup aux trois limites majeures d’Obsidian : client et serveur MIT, Tâches/Projets/Calendrier/Transcription natifs en Rust sans fatigue d’extensions, et agents Orbs encadrés dans votre dossier.',
			'Si le mobile dès aujourd’hui reste prioritaire, Joplin (synchro E2EE gratuite), Anytype (objets hors ligne), Bear (natif Apple) ou Obsidian lui-même restent des options pragmatiques.',
		],
		relatedLinks: [
			{ label: 'Comparatif Noura vs Obsidian', href: '/fr/blog/noura-vs-obsidian/' },
			{ label: 'Découvrir l’IA et les Orbs', href: '/fr/product/ai/' },
			{ label: 'Sécurité des Orbs', href: '/fr/product/orbs/' },
			{ label: 'Comparer les tarifs', href: '/fr/pricing/' },
		],
		faqs: [
			{
				question:
					'Quelles alternatives à Obsidian sont vraiment open source tout en gardant des fichiers Markdown simples ?',
				answer:
					'Noura (MIT) et Zettlr (GPL-3.0) travaillent tous deux directement sur des fichiers .md ordinaires dans un dossier sur votre disque, aux côtés de Logseq OG (AGPL-3.0, désormais en maintenance). Les autres outils libres comme TriliumNext, Joplin, Logseq 2.0 Beta et SiYuan stockent les notes dans SQLite ou des fichiers de blocs JSON.',
			},
			{
				question: 'Puis-je ouvrir mon coffre Obsidian actuel directement dans Noura ?',
				answer:
					'Oui. Faites une copie de votre coffre pour tester tranquillement, puis ouvrez ce dossier dans Noura. Noura lit vos fichiers Markdown tels quels, laisse les fichiers non modifiés identiques octet pour octet et place son index SQLite hors du dossier comme cache jetable.',
			},
			{
				question:
					'Quelle alternative à Obsidian offre une synchronisation chiffrée gratuite ?',
				answer:
					'Noura inclut un forfait Gratuit chiffré de bout en bout (100 Mo, 1 espace, jusqu’à 4 membres) ainsi qu’un serveur officiel MIT auto-hébergeable pour 0 $ sur SQLite ou PostgreSQL. Joplin propose aussi une synchro E2EE gratuite via Dropbox, OneDrive, WebDAV, Nextcloud ou S3, et Anytype offre 100 Mo gratuits.',
			},
			{
				question: 'Que sont devenus les fichiers Markdown de Logseq en 2026 ?',
				answer:
					'En juillet 2026, Logseq s’est scindé en deux : Logseq 2.0 Beta adopte une base SQLite pour les supertags et propriétés typées, tandis que Logseq OG conserve les fichiers Markdown mais passe en mode maintenance sans nouvelles fonctions.',
			},
			{
				question:
					'Comment Noura gère-t-il les agents IA par rapport aux extensions Obsidian ou à OpenClaw ?',
				answer:
					'Au lieu de relier des extensions tierces ou d’administrer un démon local séparé comme OpenClaw, Noura intègre des agents persistants (Orbs) dans votre dossier. Chaque Orb garde ses consignes et sa mémoire en Markdown, obéit à des permissions signées (Grants) et à la règle des deux (Rule of Two), et utilise vos clés API, ChatGPT Plus/Pro ou Ollama en local.',
			},
		],
	},
	es: {
		slug: 'best-obsidian-alternatives',
		title: 'Las 10 mejores alternativas a Obsidian en 2026',
		metaTitle:
			'10 mejores alternativas a Obsidian en 2026 (abiertas y locales) | Noura',
		description:
			'Compara las 10 mejores alternativas a Obsidian en 2026 en código abierto, archivos Markdown simples, sincronización gratuita o autoalojada, tareas y agentes IA.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '12 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Obsidian se ganó a miles de usuarios manteniendo las notas como archivos Markdown simples en tu disco. Aun así, incluso quienes lo aprecian topan con límites claros tras unos años: una aplicación y un servidor de sincronización de código cerrado, Sync de pago sin nivel gratuito, mayor consumo de memoria por Electron y desgaste de mantener plugins cuando intentas llevar tareas, calendarios y agentes de IA en la misma bóveda. Aquí están las 10 mejores alternativas a Obsidian en 2026, comparadas en licencia, formato, sincronización y concesiones diarias.',
		heroVisual: {
			src: '/blog/best-obsidian-alternatives-es.webp',
			alt: 'Resumen comparativo de las 10 mejores alternativas a Obsidian en 2026 según licencia abierta, almacenamiento Markdown y sincronización',
			caption:
				'Solo unas pocas alternativas a Obsidian conservan archivos Markdown simples en disco; otras cambian archivos sueltos por árboles SQLite, grafos de objetos o velocidad nativa en Apple.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'quick-comparison',
				heading: 'Las 10 mejores alternativas a Obsidian de un vistazo',
				paragraphs: [
					'Poca gente deja Obsidian porque le disguste Markdown. Lo dejan porque buscan código abierto, sincronización cifrada gratuita o autoalojada, vistas integradas de tareas y calendario sin mantener plugins, o un editor nativo más sereno.',
					'Fíjate bien en la segunda columna. Varias opciones conocidas son de código abierto pero reemplazan tu carpeta de archivos .md por una base SQLite o bloques JSON, lo que cambia cómo interactúan Git, tus scripts y las herramientas externas de IA con tus notas.',
				],
				table: {
					headers: [
						'Herramienta',
						'Código abierto y formato',
						'Ideal para',
					],
					rows: [
						[
							'1. Noura',
							'Código abierto MIT (cliente + servidor); carpeta .md simple en disco',
							'Velocidad nativa en Rust, Markdown plano, Tareas/Proyectos/Calendario/Transcripción integrados y agentes Orbs',
						],
						[
							'2. Logseq',
							'AGPL-3.0; base SQLite (2.0 Beta) o .md solo en mantenimiento (OG)',
							'Quienes llevan diarios y esquemas por bloques en árboles de viñetas',
						],
						[
							'3. TriliumNext',
							'AGPL-3.0; archivo único SQLite document.db',
							'Autoalojamiento de un árbol jerárquico infinito con clonación de notas e interfaz web Docker',
						],
						[
							'4. Joplin',
							'AGPL-3.0; SQLite local + archivos cifrados con nombres UUID al sincronizar',
							'Libretas estilo Evernote con sincronización E2EE gratuita en WebDAV, Nextcloud, Dropbox u OneDrive',
						],
						[
							'5. Anytype',
							'Protocolo MIT, apps de código visible; grafo local de objetos con E2EE',
							'Usuarios de escritorio y móvil sin conexión que quieren sincronización P2P cifrada y objetos tipados',
						],
						[
							'6. Capacities',
							'Código cerrado; SaaS en la nube con caché local',
							'Quienes se cansaron de configurar plugins y buscan PKM por objetos limpio en web y móvil',
						],
						[
							'7. Bear',
							'Código cerrado; almacén SQLite local con exportación Markdown limpia',
							'Quienes escriben en Mac y iPhone y quieren una libreta nativa rápida de Apple con etiquetas anidadas',
						],
						[
							'8. Craft',
							'Código cerrado; formato de bloques centrado en la nube con exportación Markdown',
							'Usuarios de Apple y Windows que comparten documentos visuales cuidados con clientes o equipos',
						],
						[
							'9. SiYuan',
							'AGPL-3.0; archivos locales de bloques JSON (motor Go)',
							'Autoalojamiento con transclusión de bloques, consultas SQL, tarjetas de estudio y sin suscripciones',
						],
						[
							'10. Zettlr',
							'GPL-3.0; carpeta .md simple en disco',
							'Académicos, estudiantes e investigadores que trabajan con citas de Zotero y exportación Pandoc',
						],
					],
				},
			},
			{
				id: 'why-people-look-beyond-obsidian',
				heading: 'Por qué muchos buscan una alternativa a Obsidian en 2026',
				paragraphs: [
					'Obsidian hace muy bien una tarea concreta: editar y enlazar notas Markdown dentro de una carpeta local en escritorio y móvil. El roce empieza cuando le pides a esa carpeta que sostenga el resto de tu jornada.',
					'Primero, Obsidian es software de código cerrado. Tus archivos Markdown son tuyos, pero no puedes auditar el cliente que los abre ni autoalojar el servidor oficial de sincronización. Obsidian Sync oficial parte de $4/mes con facturación anual (sin plan gratuito), empujando a quienes cuidan su presupuesto hacia Syncthing, soluciones manuales con Git en móvil o conflictos de iCloud.',
					'Segundo, el cansancio de los plugins llega rápido. Convertir una bóveda de Obsidian en gestor de tareas, tablero Kanban, calendario, grabadora de voz y espacio de IA exige encadenar media docena de plugins comunitarios, memorizar emojis en línea para fechas y arreglar vistas rotas tras actualizar. Si le sumas el consumo de memoria de Electron con Chromium, el hueco queda a la vista.',
				],
				figure: {
					src: '/blog/apps/obsidian.webp',
					alt: 'Interfaz de escritorio de Obsidian en modo oscuro con árbol de archivos, nota Markdown, vista de grafo y menciones enlazadas',
					caption:
						'Obsidian en modo oscuro con barra lateral de archivos y etiquetas, una nota Markdown abierta junto a la vista de grafo y paneles de esquema y enlaces inversos a la derecha.',
					width: 1920,
					height: 1018,
				},
			},
			{
				id: 'noura',
				heading:
					'1. Noura: código abierto MIT, archivos Markdown simples, flujos integrados y Orbs',
				paragraphs: [
					'Noura conserva la mejor decisión de Obsidian, guardar todo como archivos Markdown simples en una carpeta normal en disco, y resuelve los puntos que alejan a muchos usuarios. Tanto la app nativa de escritorio (escrita en Rust y egui para macOS, Windows y Linux) como el servidor oficial de sincronización cifrada de extremo a extremo son código abierto bajo licencia MIT. SQLite queda estrictamente fuera de tu espacio como caché de búsqueda desechable que se reconstruye desde tus archivos si la borras, y las notas sin cambios permanecen idénticas byte por byte.',
					'En vez de mandarte a buscar plugins comunitarios para trabajar cada día, Noura trae sus herramientas principales como plugins WebAssembly oficiales que activas o desactivas por carpeta: Tareas (vistas Hoy, Próximos 7 días, Todas y Mis listas), Proyectos (Tablero, Lista y Archivos), Calendario (mes, semana y día con tareas fechadas) y Dictado y Transcripción de reuniones gratuitos sin conexión que capturan micrófono y audio del sistema directo en tu equipo.',
					'Noura también responde al giro de 2026 hacia agentes de IA persistentes sin obligarte a pegar scripts externos. Muchos usuarios de Obsidian hoy hacen malabares con demonios locales como OpenClaw junto a su bóveda, o pagan por agentes en máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus (que tuvo que borrar meses de datos durante el cierre de su compra por Meta en 2026). Noura integra agentes persistentes llamados Orbs directo en tu carpeta. Cada Orb guarda instrucciones y memoria persistente en Markdown en disco, corre por horario o disparadores, valida Grants firmados antes de actuar y aplica la Regla de Dos para impedir que una lectura web o una nota compartida filtre tus archivos en silencio. Los Orbs usan tus claves API guardadas en el llavero del sistema, inicio de sesión ChatGPT Plus o Pro, o modelos locales con Ollama, mientras noura mcp expone la misma carpeta a Claude o Cursor.',
					'La sincronización E2EE alojada parte de un plan Gratis (100 MB, 1 espacio de trabajo, hasta 4 miembros), seguido de Standard ($4/mes anual o $5 mensual, hasta 20 miembros) y Plus ($8/mes anual o $10 mensual, hasta 20 miembros). Si prefieres pagar cero para siempre, autoaloja el servidor MIT en SQLite o PostgreSQL.',
				],
				bullets: [
					'Puntos fuertes: cliente Rust y servidor de sincronización MIT de código abierto, archivos .md simples compatibles con bóvedas existentes, Tareas/Proyectos/Calendario nativos, transcripción de reuniones gratuita sin conexión y agentes Orbs con sincronización alojada Gratis de 100 MB o autoalojamiento por $0.',
					'Limitaciones: hoy solo escritorio en macOS, Windows y Linux (clientes móviles en hoja de ruta), y una biblioteca de plugins de terceros más pequeña que los más de 2000 plugins de Obsidian.',
					'Ideal para: usuarios de Obsidian que buscan archivos Markdown simples en disco, código abierto, rendimiento nativo en Rust, tareas y transcripción integradas y agentes persistentes seguros.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Aplicación de escritorio de Noura mostrando un árbol de carpetas Markdown simples junto a una nota abierta',
					caption:
						'Apunta Noura hacia una copia de tu carpeta Markdown actual para editar notas, organizar tareas y mantener intactos byte por byte los archivos sin cambios.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'logseq',
				heading:
					'2. Logseq: editor de bloques de código abierto tras la división de julio de 2026',
				paragraphs: [
					'Durante años, Logseq fue la respuesta abierta natural para quienes preferían diarios y esquemas de viñetas al estilo Roam frente al enfoque de páginas de Obsidian. Bajo licencia AGPL-3.0, permite referenciar viñetas concretas entre páginas, anotar PDF con comodidad y convertir bloques en tarjetas de repetición espaciada.',
					'Esa historia cambió en julio de 2026 cuando Logseq se dividió en dos ramas. Logseq 2.0 Beta mete todo el grafo en una base SQLite para habilitar superetiquetas, propiedades tipadas y consultas rápidas, mientras Logseq OG queda como aplicación Markdown en modo de mantenimiento sin recibir las nuevas capacidades. Si los archivos Markdown simples en disco son innegociables para ti, Logseq OG se siente congelado; si adoptas Logseq 2.0 Beta, renuncias a los archivos .md sueltos.',
				],
				bullets: [
					'Puntos fuertes: código abierto AGPL-3.0, flujo natural de diarios, referencias a nivel de bloque y buena anotación de PDF.',
					'Limitaciones: la división de julio de 2026 deja el Markdown simple en Logseq OG (solo mantenimiento) mientras Logseq 2.0 Beta pasa a SQLite; escribir prosa extensa en viñetas anidadas resulta estrecho.',
					'Ideal para: personas que piensan en esquemas y diarios por bloques y aceptan pasar a la base SQLite de Logseq.',
				],
				figure: {
					src: '/blog/apps/logseq.webp',
					alt: 'Interfaz de escritorio de Logseq mostrando el diario con esquema de viñetas anidadas y enlaces entre páginas',
					caption:
						'Vista de diario de Logseq con accesos laterales a pizarras, tarjetas de estudio y grafo, además de viñetas anidadas conectadas por dobles corchetes.',
					width: 983,
					height: 847,
				},
			},
			{
				id: 'triliumnext',
				heading:
					'3. TriliumNext: árbol infinito de código abierto con clonación e interfaz web',
				paragraphs: [
					'TriliumNext (TriliumNext/Trilium, AGPL-3.0) asumió el relevo comunitario oficial de Trilium Notes en junio de 2025. Donde Obsidian apuesta por carpetas planas y enlaces inversos, TriliumNext sobresale en jerarquías profundas. Puedes clonar cualquier nota en varias ramas del árbol para que un documento viva bajo un proyecto y bajo un tema de referencia sin duplicar texto. Los scripts en JavaScript, mapas de relaciones, Excalidraw y la interfaz web autoalojada en Docker lo hacen popular en servidores caseros.',
					'Las concesiones conviene tenerlas claras antes de migrar. TriliumNext guarda todo en un solo archivo SQLite (document.db) en vez de archivos Markdown sueltos que puedas abrir en VS Code o Vim. Carece de gestor oficial de tareas para el día a día y sigue sin aplicación oficial para iOS.',
				],
				bullets: [
					'Puntos fuertes: código abierto AGPL-3.0, árbol infinito con clonación real, scripts integrados e interfaz web rápida autoalojada en Docker.',
					'Limitaciones: archivo único SQLite document.db en lugar de archivos Markdown simples, sin gestor de tareas nativo y sin app oficial para iOS.',
					'Ideal para: quienes autoalojan sus herramientas y quieren una wiki personal profundamente jerarquizada accesible desde el navegador.',
				],
				figure: {
					src: '/blog/apps/trilium.webp',
					alt: 'Interfaz de escritorio de TriliumNext con el árbol jerárquico de notas, editor enriquecido, tabla de contenidos y vista móvil',
					caption:
						'Interfaz de escritorio de TriliumNext con el árbol plegable de notas, editor enriquecido, tabla de contenidos a la derecha y diseño web móvil.',
					width: 1920,
					height: 1315,
				},
			},
			{
				id: 'joplin',
				heading:
					'4. Joplin: libretas abiertas con sincronización cifrada gratuita en todas partes',
				paragraphs: [
					'Joplin es una aplicación de notas local primero bajo AGPL-3.0 organizada en libretas y etiquetas para macOS, Windows, Linux, iOS y Android. Su mayor ventaja frente a Obsidian es la libertad de sincronización: incluye cifrado de extremo a extremo gratuito sobre Dropbox, OneDrive, WebDAV, Nextcloud o S3 sin suscripción, además de Joplin Cloud opcional.',
					'En la práctica, Joplin se siente muy distinto a una carpeta Markdown simple. Guarda las notas en una base SQLite local y sube archivos con nombres UUID a tu proveedor de almacenamiento, así que no puedes navegar archivos .md legibles en Finder ni usarlos directo con Git. Su interfaz en Electron se ve utilitaria frente a editores más nuevos y sus tareas son casillas básicas en notas.',
				],
				bullets: [
					'Puntos fuertes: código abierto AGPL-3.0, apps confiables de escritorio y móvil, Web Clipper y sincronización E2EE gratuita en WebDAV, Nextcloud, Dropbox y OneDrive.',
					'Limitaciones: almacenamiento SQLite con archivos de sincronización con nombres UUID en vez de carpetas Markdown limpias, interfaz Electron utilitaria y tareas centradas en notas.',
					'Ideal para: exusuarios de Evernote u Obsidian que priorizan sincronización cifrada gratuita multiplataforma por encima de abrir archivos .md en disco.',
				],
				figure: {
					src: '/blog/apps/joplin.webp',
					alt: 'Interfaces de escritorio y móvil de Joplin mostrando libretas, etiquetas, lista de notas, lista de verificación, tabla e imágenes',
					caption:
						'Joplin en escritorio y móvil con libretas y etiquetas a la izquierda, lista buscable de notas y una nota con listas, tabla e imágenes adjuntas.',
					width: 1920,
					height: 1170,
				},
			},
			{
				id: 'anytype',
				heading:
					'5. Anytype: grafo local de objetos con E2EE para escritorio y móvil',
				paragraphs: [
					'Anytype atrae a usuarios de Obsidian que buscan más estructura integrada y sincronización móvil cifrada sin montar consultas Dataview. Notas, tareas, libros, personas y proyectos son objetos tipados conectados mediante Relaciones y Conjuntos, guardados localmente en tu equipo y sincronizados punto a punto en red local o nodos cifrados (Gratis incluye 100 MB; los planes de pago empiezan alrededor de $4/mes anual).',
					'Pasar de Obsidian a Anytype implica dejar los archivos Markdown simples en disco por un grafo interno cifrado. El protocolo any-sync tiene licencia MIT, pero los clientes usan una licencia de código visible y no código abierto OSI, y aprender cómo interactúan Sets, Collections y Relations lleva paciencia.',
				],
				bullets: [
					'Puntos fuertes: velocidad local en escritorio y móvil, cifrado E2EE integrado y sincronización LAN punto a punto, más objetos tipados sin instalar plugins.',
					'Limitaciones: almacén interno cifrado en vez de archivos Markdown simples, curva conceptual exigente y clientes bajo licencia de código visible.',
					'Ideal para: usuarios enfocados en la privacidad que quieren sincronización móvil sin conexión y vistas de objetos estructurados sin escribir consultas Dataview.',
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
				id: 'capacities',
				heading: '6. Capacities: PKM por objetos sin mantenimiento de plugins',
				paragraphs: [
					'Muchos usuarios de Obsidian pasan más fines de semana ajustando fragmentos CSS y tableros Dataview que escribiendo. Capacities elimina esa tentación con tipos de objetos definidos y cuidados (Notas diarias, Personas, Libros, Reuniones, Enlaces web), buena tipografía y enlaces inversos en escritorio, web y móvil.',
					'La concesión es volver a un SaaS en la nube de código cerrado. Capacities guarda caché local para trabajar sin conexión, pero no te da una carpeta abierta de archivos Markdown ni opción autoalojada. Su plan gratuito Basic cubre bien las notas base, mientras las tareas, integraciones de calendario, consultas e IA requieren Pro ($9.99/mes anual).',
				],
				bullets: [
					'Puntos fuertes: cero configuración de plugins, diseño visual sereno, buenas notas diarias y enlaces limpios entre objetos en todas las plataformas.',
					'Limitaciones: SaaS cerrado en la nube, sin propiedad de carpetas Markdown simples, sin autoalojamiento y flujos de tareas solo en plan de pago.',
					'Ideal para: usuarios cansados de afinar Obsidian que quieren un PKM estructurado listo desde el primer día.',
				],
				figure: {
					src: '/blog/apps/capacities.webp',
					alt: 'Interfaz de escritorio de Capacities mostrando una nota diaria con etiquetas de tipos de objeto, tarjetas de agenda y barra lateral de calendario',
					caption:
						'Vista de nota diaria en Capacities con accesos rápidos de objetos arriba, bloques de rutina y agenda al centro y calendario a la derecha.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'bear',
				heading: '7. Bear: app nativa rápida de escritura Markdown para Apple',
				paragraphs: [
					'Si trabajas exclusivamente en macOS e iOS y solo buscas una app rápida y nativa para escribir en Markdown sin el peso de Electron, Bear tiene muy poco que reprocharle. Las etiquetas anidadas ordenan las notas sin carpetas rígidas, la tipografía es nítida, tablas y bloques de código se muestran en línea y Bear Pro ($3.99/mes o $39.99/año, ahora con Bear Web) sincroniza mediante iCloud.',
					'Bear es de código cerrado y vive dentro del ecosistema Apple sin aplicación de escritorio para Windows ni Linux. También guarda las notas en una base SQLite local en vez de una carpeta de archivos .md en disco, y no ofrece API de plugins, tableros de proyectos ni agentes integrados.',
				],
				bullets: [
					'Puntos fuertes: velocidad nativa genuina en Apple, editor Markdown agradable, organización con etiquetas anidadas y sincronización sencilla por iCloud.',
					'Limitaciones: solo Apple, código cerrado, base SQLite interna en lugar de carpetas Markdown simples y sin plugins ni gestión de proyectos.',
					'Ideal para: escritores de Mac y iPhone que buscan una libreta Markdown tranquila y no necesitan Linux, Windows ni extensiones.',
				],
				figure: {
					src: '/blog/apps/bear.webp',
					alt: 'Interfaz de Bear en macOS mostrando una barra lateral oscura de etiquetas, lista de notas con vistas previas y un editor Markdown limpio',
					caption:
						'Bear en macOS con etiquetas anidadas en la barra lateral oscura, vistas previas de notas al centro y editor Markdown compatible con avisos, listas, tablas e imágenes.',
					width: 1920,
					height: 1403,
				},
			},
			{
				id: 'craft',
				heading: '8. Craft: documentos nativos pulidos y entrega a clientes',
				paragraphs: [
					'Craft apunta a convertir notas en documentos que da gusto enviar a otras personas. Tarjetas, subpáginas anidadas, tipografía cuidada y enlaces web compartibles en un clic se sienten nativos en macOS e iOS, con soporte en Windows y web. Starter es gratuito hasta 1500 bloques y Plus cuesta entre $6.40 y $8 al mes con facturación anual.',
					'Craft es un editor por bloques cerrado centrado en la nube, no una bóveda Markdown local. Puedes exportar a Markdown, pero no puedes tratar tu espacio como una carpeta de archivos de texto para Git, scripts o herramientas locales de IA.',
				],
				bullets: [
					'Puntos fuertes: tacto nativo en Apple, documentos compartibles muy cuidados, tarjetas visuales y notas diarias sencillas.',
					'Limitaciones: almacenamiento en bloques en la nube de código cerrado, sin carpeta Markdown simple, sin ecosistema de plugins y límite de bloques en el plan gratuito.',
					'Ideal para: consultores, diseñadores y fundadores que priorizan la presentación y entrega a clientes por encima de los archivos locales.',
				],
				figure: {
					src: '/blog/apps/craft.webp',
					alt: 'Interfaz de escritorio de Craft mostrando una cuadrícula de tarjetas de documentos por colores con Tasks, Calendar y Folders en la barra lateral',
					caption:
						'Craft en macOS en su cuadrícula All Docs, con notas con bordes de color junto a accesos laterales para Tasks, Calendar, favoritos y carpetas.',
					width: 1920,
					height: 781,
				},
			},
			{
				id: 'siyuan',
				heading: '9. SiYuan: PKM abierto local por bloques',
				paragraphs: [
					'SiYuan (AGPL-3.0) reúne transclusión por bloques, vistas de esquema, enlaces inversos, anotación de PDF, tarjetas de repetición espaciada y consultas SQL en una aplicación local rápida impulsada por un motor en Go. Quienes autoalojan pueden sincronizar vía Docker, S3 o WebDAV, y la sincronización oficial usa un pago único en lugar de suscripción mensual.',
					'A diferencia de Obsidian o Noura, SiYuan guarda cada página como archivo interno de bloques JSON en vez de Markdown simple en disco. Su interfaz densa con múltiples paneles y ajustes también exige tiempo de aprendizaje.',
				],
				bullets: [
					'Puntos fuertes: código abierto AGPL-3.0, referencias de bloques, tarjetas integradas, consultas SQL y sincronización autoalojada sin cuotas mensuales.',
					'Limitaciones: guarda archivos de bloques JSON en vez de .md simples, interfaz cargada y curva de aprendizaje más alta.',
					'Ideal para: usuarios técnicos avanzados que buscan transclusión de bloques abierta y sincronización autoalojada sin pagos recurrentes.',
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
				id: 'zettlr',
				heading:
					'10. Zettlr: editor Markdown simple y abierto para escritura académica',
				paragraphs: [
					'Zettlr es una de las pocas herramientas de esta lista junto con Noura que trabaja directamente sobre una carpeta normal de archivos .md bajo licencia abierta OSI (GPL-3.0). Corre gratis en macOS, Windows y Linux sin cuenta ni telemetría, y suma búsqueda de citas de Zotero y BibTeX, estilos CSL, compilación de proyectos y exportación vía Pandoc a DOCX, PDF y LaTeX.',
					'Como Zettlr está centrado de lleno en redacción y publicación académica, deja fuera la capa de espacio de trabajo diario: no tiene aplicación móvil, ni servicio integrado de sincronización, ni vistas de tareas o calendario, y sigue corriendo sobre Electron.',
				],
				bullets: [
					'Puntos fuertes: código abierto GPL-3.0 totalmente gratuito, carpetas Markdown simples en disco, citas nativas de Zotero y exportación con Pandoc.',
					'Limitaciones: sin aplicación móvil, sin sincronización integrada, sin flujos de tareas/proyectos/calendario y motor Electron.',
					'Ideal para: estudiantes de posgrado, investigadores y autores académicos que buscan un entorno Markdown abierto conectado con Zotero.',
				],
				figure: {
					src: '/blog/apps/zettlr.webp',
					alt: 'Editor de escritorio Zettlr mostrando carpetas de espacio de trabajo, frontmatter YAML, un borrador académico en Markdown y un panel de referencias',
					caption:
						'Zettlr con carpetas del espacio a la izquierda, borrador académico con frontmatter YAML y citas al centro, y barra lateral de bibliografía a la derecha.',
					width: 1419,
					height: 906,
				},
			},
			{
				id: 'moving-your-vault',
				heading:
					'Cómo probar una alternativa a Obsidian sin tocar tu bóveda principal',
				paragraphs: [
					'Si tu bóveda de Obsidian guarda años de trabajo, nunca la conviertas directamente el primer día. Duplica primero la carpeta y abre la copia en la herramienta que quieras evaluar.',
					'Con aplicaciones de archivos planos como Noura o Zettlr no hay asistentes de importación que rompan enlaces o dupliquen adjuntos. Copia tu carpeta, ábrela en Noura, activa Tareas, Calendario, Transcripción o IA en Ajustes > Complementos y comprueba cómo se comportan tus notas en trabajo diario real. Si decides seguir en Obsidian, tu carpeta original no sufrió ningún cambio.',
					'Decide según tu fricción principal: elige Noura por código abierto MIT, velocidad Rust, archivos Markdown simples, tareas y transcripción sin conexión integradas y agentes Orbs aislados; elige Joplin por sincronización móvil cifrada gratuita; elige TriliumNext para un árbol web autoalojado; o elige Zettlr para citas académicas sobre Markdown plano.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Chat IA y Orbs de Noura operando directamente sobre notas Markdown simples dentro de una carpeta local',
					caption:
						'El chat IA y los Orbs integrados de Noura leen y escriben archivos Markdown simples en tu carpeta usando claves API BYOK, ChatGPT Plus/Pro o modelos locales Ollama.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'En esta lista, solo Noura y Zettlr combinan una licencia abierta OSI con archivos .md simples en disco (junto a Logseq OG en mantenimiento); Joplin, TriliumNext, Logseq 2.0, Anytype y SiYuan guardan notas en bases de datos o bloques JSON.',
			'Noura ataca de una vez las tres mayores quejas sobre Obsidian: cliente de escritorio y servidor de sincronización MIT abiertos, Tareas/Proyectos/Calendario/Transcripción nativos en Rust sin fatiga de plugins y agentes Orbs aislados en tu carpeta.',
			'Si hoy tu prioridad absoluta son las apps móviles, Joplin (E2EE gratuito), Anytype (grafo local de objetos), Bear (nativo en Apple) o quedarte en Obsidian siguen siendo opciones prácticas.',
		],
		relatedLinks: [
			{
				label: 'Comparativa a fondo: Noura vs. Obsidian',
				href: '/es/blog/noura-vs-obsidian/',
			},
			{ label: 'Explorar IA y Orbs', href: '/es/product/ai/' },
			{ label: 'Cómo se protegen los Orbs', href: '/es/product/orbs/' },
			{
				label: 'Comparar precios de sincronización',
				href: '/es/pricing/',
			},
		],
		faqs: [
			{
				question:
					'¿Qué alternativas a Obsidian son realmente de código abierto y mantienen archivos Markdown simples?',
				answer:
					'Noura (MIT) y Zettlr (GPL-3.0) conservan tus notas como archivos .md normales dentro de una carpeta común en disco, junto con Logseq OG en modo de mantenimiento (AGPL-3.0). Otras opciones abiertas como TriliumNext, Joplin, Logseq 2.0 Beta y SiYuan guardan las notas en bases de datos SQLite o archivos de bloques JSON.',
			},
			{
				question:
					'¿Puedo abrir mi bóveda actual de Obsidian directamente en Noura?',
				answer:
					'Sí. Haz una copia de tu carpeta de bóveda para probar con tranquilidad y ábrela en Noura. Noura lee notas Markdown estándar directamente, deja los archivos sin cambios idénticos byte por byte al abrir y cerrar, y guarda su índice de búsqueda SQLite fuera del espacio de trabajo como caché reconstruible.',
			},
			{
				question:
					'¿Qué alternativa a Obsidian ofrece sincronización cifrada de extremo a extremo gratuita?',
				answer:
					'Noura ofrece un plan alojado E2EE Gratis (100 MB, 1 espacio de trabajo, hasta 4 miembros) además de un servidor oficial MIT que puedes autoalojar por $0 en SQLite o PostgreSQL. Joplin también incluye sincronización E2EE gratis sobre Dropbox, OneDrive, WebDAV, Nextcloud o S3, y Anytype incluye un nivel cifrado gratuito de 100 MB.',
			},
			{
				question:
					'¿Qué pasó con los archivos Markdown de Logseq en 2026?',
				answer:
					'En julio de 2026, Logseq se dividió en Logseq 2.0 Beta, que utiliza una base de datos SQLite para superetiquetas y propiedades tipadas, y Logseq OG, que mantiene archivos Markdown simples pero pasó a modo de mantenimiento sin nuevas funciones de base de datos.',
			},
			{
				question:
					'¿Cómo gestiona Noura los agentes de IA frente a los plugins de Obsidian o OpenClaw?',
				answer:
					'En lugar de enlazar plugins comunitarios o mantener un demonio local separado como OpenClaw, Noura integra agentes persistentes Orbs dentro de tu carpeta de trabajo. Cada Orb guarda instrucciones y memoria en Markdown en disco, corre bajo Grants firmados y comprobaciones de la Regla de Dos, y se conecta a claves API BYOK, ChatGPT Plus/Pro o modelos locales Ollama.',
			},
		],
	},
};
