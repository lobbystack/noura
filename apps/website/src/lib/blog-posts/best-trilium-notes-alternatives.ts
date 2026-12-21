import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'best-trilium-notes-alternatives',
		title: '7 Best Trilium Notes Alternatives in 2026',
		metaTitle: '7 Best Trilium Notes Alternatives in 2026 | Noura',
		description:
			'Compare the 7 best Trilium Notes and TriliumNext alternatives in 2026 for self-hosters seeking plain Markdown files, clean UI, native tasks, and AI agents.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '10 min read',
		author: 'Noura Team',
		lead: 'TriliumNext revived Trilium Notes under active AGPL-3.0 maintenance in June 2025, keeping its infinite note tree, cloning, hoisting, CKEditor 5 editor, #calendarRoot Day Notes, and free self-hosted web UI alive. Even with those updates, many self-hosters look for Trilium Notes alternatives in 2026 because everything still lives inside SQLite document.db, client and server versions stay lockstep-coupled, and daily tasks still require custom templates and scripts. Here are seven strong alternatives and their trade-offs.',
		heroVisual: {
			src: '/blog/best-trilium-notes-alternatives-en.webp',
			alt: 'Comparison card for the 7 best Trilium Notes alternatives in 2026 featuring Noura, Obsidian, SiYuan, Joplin, Logseq, Anytype, and BookStack',
			caption:
				'Seven open-source and local-first Trilium Notes alternatives compared on file storage, self-hosting, tasks, and long-term portability.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-people-leave-trilium',
				heading: 'Why self-hosters look past TriliumNext in 2026',
				paragraphs: [
					'TriliumNext/Trilium remains one of the best open-source tools for deep hierarchical thinking. Few apps let you clone the same note into three branches of an infinite tree, hoist a single subtree into focus, write rich pages in CKEditor 5, organize daily entries under #calendarRoot, and open the whole knowledge base from any browser via a free self-hosted Docker container.',
					'People move away from Trilium for structural reasons that updates cannot easily patch. First, every note, relation, and attachment sits inside a single SQLite file called document.db. You cannot browse plain Markdown files in your filesystem, run Git diffs, edit a note in Neovim, or point external tools at a readable folder without exporting first.',
					'Sync and daily workflow add more friction. Desktop and mobile sync requires your client and self-hosted server to match versions tightly, so upgrading one side stalls sync until the other catches up. TriliumNext has no native first-party task manager or project board unless you assemble templates and JavaScript scripts, and rapid upstream refactors have broken older community scripts. The desktop UI remains utilitarian, the Capacitor Android app lacks background sync, and there is still no official iOS app.',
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
				id: 'quick-comparison',
				heading: 'How the 7 Trilium Notes alternatives compare',
				paragraphs: [
					'Trilium users usually care about at least one of three things: open-source self-hosting, deep structure, or owning their data offline. These seven tools balance those priorities in different ways.',
				],
				table: {
					headers: ['Tool', 'Storage & self-hosting', 'Best for'],
					rows: [
						[
							'Noura',
							'Plain .md folder (disposable SQLite cache); MIT self-hosted E2EE sync (SQLite or PostgreSQL)',
							'Clean native Rust workspace with Tasks, Projects, Calendar, Transcription, and Orbs',
						],
						[
							'Obsidian',
							'Plain .md vault; no official self-hosted sync (Git/Syncthing or paid Obsidian Sync)',
							'Deep personal knowledge bases needing backlinks, mobile apps, and 2,000+ plugins',
						],
						[
							'SiYuan',
							'Local .sy JSON block files; AGPL-3.0 Docker web UI + paid PRO unlock for S3/WebDAV sync',
							'Self-hosters who want a Trilium-like browser UI plus block-level transclusion',
						],
						[
							'Joplin',
							'Local SQLite + UUID sync files; free E2EE over WebDAV, Nextcloud, S3, or Joplin Server',
							'Open-source E2EE notebooks across desktop, iOS, and Android with flexible sync',
						],
						[
							'Logseq',
							'Logseq OG (.md, maintenance) or Logseq DB (SQLite + Markdown Mirror); no web UI',
							'Daily bullet outliners who want typed properties and supertags like Trilium attributes',
						],
						[
							'Anytype',
							'Local encrypted object DB; free LAN P2P sync or self-hosted any-sync Docker stack',
							'Typed object graphs and custom relations with mobile apps and local-first E2EE',
						],
						[
							'BookStack',
							'MySQL server DB; simple MIT Docker/PHP web app with built-in auth',
							'Self-hosted hierarchical documentation accessed from any desktop or mobile browser',
						],
					],
				},
			},
			{
				id: 'noura',
				heading: '1. Noura: plain Markdown folders, MIT E2EE self-hosting, and built-in Orbs',
				paragraphs: [
					'Noura flips Trilium’s database model upside down. Every note, task, project brief, calendar entry, meeting transcript, and AI chat lives as an ordinary Markdown file inside a regular folder on your disk. Noura keeps a local index.sqlite strictly as a disposable search cache: delete it at any time, and Noura rebuilds the exact same workspace from your files.',
					'The desktop app is written natively in Rust with egui for macOS, Windows, and Linux under the MIT license. The interface starts faster and feels calmer than Electron apps. Self-hosters get an official MIT end-to-end encrypted sync server in a single Rust binary that runs on SQLite on a $5 VPS or scales to PostgreSQL and S3-compatible storage, without the server ever holding decryption keys. Hosted E2EE sync is also available with a Free tier (100 MB, 1 workspace, up to 4 members), Standard ($4/mo yearly or $5 monthly for 1 GB), and Plus ($8/mo yearly or $10 monthly for 10 GB).',
					'Instead of wiring up #calendarRoot templates and JavaScript scripts for daily execution, Noura ships first-party WebAssembly plugins you can toggle per folder: Tasks (Today, Next 7 days, All, and My lists), Projects (Board, List, and Files), Calendar (month, week, and day views linked to dated tasks), and local offline Dictation and Meeting Transcription. Because plugins run inside Wasmtime on a public Rust and TypeScript SDK, custom workflows stay sandboxed and clean across upgrades.',
					'Noura also answers 2026’s shift from basic AI chat windows to persistent, long-running agents. While tools like OpenClaw run locally and cloud-VM agents like Claude Duet, Grok Bot, Meta Muse, and Manus keep agent state on remote servers (where Manus had to wipe months of user data during its 2026 Meta unwind), Noura integrates persistent agents called Orbs directly into your Markdown folder. Orbs use plain Markdown instructions and persistent Markdown memory, run on schedules or triggers, enforce scoped Grants and Rule of Two safety gating against prompt injection, and work with BYOK API keys, ChatGPT Plus/Pro, or local Ollama models.',
				],
				bullets: [
					'Pros: plain .md folder with disposable SQLite cache, clean native Rust UI, MIT client and self-hosted E2EE sync server, built-in Tasks, Projects, Calendar, offline Transcription, and Orbs.',
					'Cons: desktop-only today on macOS, Windows, and Linux (no official web UI or mobile apps yet), standard folders do not replicate Trilium’s multi-parent note cloning, and a younger plugin catalog.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop app showing a clean workspace folder tree of plain Markdown files next to an open note',
					caption:
						'Unlike document.db, Noura stores every note, task, project, and transcript as an ordinary Markdown file inside a folder you can open, back up, or version with Git.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'obsidian',
				heading: '2. Obsidian: plain Markdown vault with deep plugins and backlinks',
				paragraphs: [
					'Obsidian gives former Trilium users direct plain-text Markdown ownership paired with a massive plugin ecosystem and mature iOS and Android apps. Properties, backlinks, Canvas, and Dataview cover much of the relational power people rely on in Trilium attributes.',
					'For self-hosters who chose Trilium because it is open source and free to run on their own server, Obsidian introduces friction. Both the desktop client and Obsidian Sync are closed source, there is no official self-hosted sync server (you rely on Git, Syncthing, or community plugins like LiveSync), and structured tasks or calendar views require third-party plugins.',
				],
				bullets: [
					'Pros: readable .md files, mature iOS and Android apps, 2,000+ community plugins, strong backlinks, and flexible local sync workarounds.',
					'Cons: closed-source Electron app and sync service, no official self-hosted sync server, no built-in web UI, and tasks/calendars require manual plugin assembly.',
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
				id: 'siyuan',
				heading: '3. SiYuan: AGPL-3.0 block PKM with a self-hosted Docker web UI',
				paragraphs: [
					'If Trilium’s self-hosted web interface and deep internal references are your top requirements, SiYuan is the closest structural match. Licensed under AGPL-3.0, SiYuan runs via an official Docker container that serves a full browser workspace, alongside native desktop and mobile apps. Every paragraph, heading, and list item gets a stable block ID for transclusion, backlinks, SQL query embeds, flashcards, and PDF annotations.',
					'SiYuan stores documents as structured .sy JSON block files instead of plain Markdown (though it exports standard Markdown cleanly), and turning on built-in S3 or WebDAV multi-device sync requires a one-time PRO purchase around $64 to $96.',
				],
				bullets: [
					'Pros: AGPL-3.0 open source, self-hosted Docker web UI, block-level transclusion and SQL queries, desktop plus mobile apps, and free offline local use.',
					'Cons: stores notes in .sy JSON files rather than raw .md files, native S3/WebDAV sync requires a paid PRO unlock, and the interface can feel crowded.',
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
				id: 'joplin',
				heading: '4. Joplin: open-source E2EE notebooks with flexible sync backends',
				paragraphs: [
					'Joplin trades Trilium’s infinite cloning tree and scripting engine for simpler notebooks and reliable cross-platform E2EE sync. You can point Joplin at Nextcloud, WebDAV, S3, Dropbox, OneDrive, or a self-hosted Joplin Server, and sync across desktop, iOS, and Android without strict client-server version lockstep breaking every minor upgrade.',
					'Joplin still shares several of Trilium’s older pain points: notes live in a local SQLite database with UUID-named sync files instead of readable Markdown folders, the Electron UI feels dated, and to-dos remain basic checkbox notes.',
				],
				bullets: [
					'Pros: open source, free client-side E2EE over WebDAV, Nextcloud, S3, or Dropbox, mature iOS and Android apps, and a dependable browser web clipper.',
					'Cons: local SQLite storage with opaque UUID sync files, no infinite note cloning or hoisting, dated Electron UI, and limited task or project views.',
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
				id: 'logseq',
				heading: '5. Logseq: open-source outliner with typed properties',
				paragraphs: [
					'Trilium users who leaned heavily on #calendarRoot Day Notes and promoted attributes often like Logseq’s daily journal workflow and outliner blocks. Under Logseq DB (the SQLite-backed track that emerged from Logseq’s July 2026 split), supertags and typed properties provide structured queries without writing JavaScript templates.',
					'Before switching, weigh the July 2026 split carefully. Logseq OG keeps direct plain Markdown folders on disk, yet sits in maintenance mode with no new features. Logseq DB moves back to a SQLite database with an optional one-way Markdown Mirror, and Logseq offers no self-hosted browser UI like TriliumNext.',
				],
				bullets: [
					'Pros: AGPL open source, fast daily journal and block outliner, bidirectional links, and supertags/typed properties in Logseq DB.',
					'Cons: plain-Markdown Logseq OG is in maintenance mode while Logseq DB uses SQLite; no self-hosted web UI, and outlining feels unnatural for long prose.',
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
				heading: '6. Anytype: local-first E2EE object graph with self-hosted sync',
				paragraphs: [
					'Anytype appeals to Trilium builders who use custom attributes, relations, and templates to model books, people, projects, and research notes. Everything is a typed object with customizable layouts, stored locally with client-side end-to-end encryption. Devices sync peer-to-peer on a local network for free, with desktop, iOS, and Android apps plus 100 MB of free encrypted remote backup.',
					'Self-hosters can run the official any-sync Docker Compose stack instead of Anytype’s servers, though it is much heavier than Trilium’s single container because it coordinates MongoDB, Redis, S3-compatible storage, and multiple sync nodes (community single-container bundles ease this somewhat). Like Trilium, Anytype does not expose a plain Markdown folder on disk, and its desktop/mobile clients use a source-available license, not an OSI open-source license.',
				],
				bullets: [
					'Pros: strong typed objects and relations, local-first E2EE, free LAN P2P sync, desktop plus iOS/Android apps, and self-hostable any-sync backend.',
					'Cons: local binary/SQLite object store instead of plain .md files, source-available client license, and a heavy official multi-container self-hosting stack.',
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
				id: 'bookstack',
				heading: '7. BookStack: MIT self-hosted hierarchical wiki for browser access',
				paragraphs: [
					'If you mainly used TriliumNext as a self-hosted personal wiki or team handbook accessed through a web browser, BookStack is the cleanest open-source replacement. Licensed under MIT, BookStack organizes content into a strict four-level hierarchy (Shelves, Books, Chapters, and Pages) that keeps large knowledge bases tidy without requiring plugins or scripts.',
					'Deploying BookStack on a small VPS takes one straightforward Docker Compose setup with PHP and MySQL, built-in user authentication (no external OIDC server required), and a choice between WYSIWYG and Markdown editing. BookStack is strictly a server-first web application backed by MySQL, with no offline local-first desktop app, no client-side E2EE, and no personal task or AI agent tools.',
				],
				bullets: [
					'Pros: true MIT license, clean Shelves/Books/Chapters/Pages hierarchy, simple Docker deployment with built-in auth, both WYSIWYG and Markdown editors, and responsive mobile browser access.',
					'Cons: requires a live server (no offline local-first desktop app), MySQL database storage instead of local .md files, no client-side E2EE, and no built-in task manager or AI workflows.',
				],
				figure: {
					src: '/blog/apps/bookstack.webp',
					alt: 'BookStack web wiki interface showing book navigation, formatted documentation page, revision details, and actions',
					caption:
						'BookStack browser view with hierarchical book navigation on the left, a documentation page in the center, and revision history and permission actions on the right.',
					width: 1920,
					height: 1049,
				},
			},
			{
				id: 'migrating-off-trilium',
				heading: 'Moving off document.db without breaking your folder structure',
				paragraphs: [
					'Because TriliumNext keeps everything inside document.db, start by exporting a subtree or your entire root tree from Trilium’s menu as Markdown (ZIP). Trilium writes nested subdirectories that mirror your tree along with embedded images and attachments.',
					'Keep two quirks in mind during cleanup: cloned notes that live in multiple branches duplicate as separate files on export, and custom JavaScript scripts or Trilium-specific relation widgets will not translate automatically. Unzip the archive into a regular folder on your laptop, test opening it in Noura or Obsidian without deleting document.db, and verify links and attachments before retiring your old server.',
					'If you relied on #calendarRoot Day Notes and custom JS widgets to track tasks in Trilium, Noura lets you drop those scripts completely. Turning on the built-in Tasks and Calendar plugins gives you month, week, and day schedules tied straight to dated Markdown tasks inside the same folder.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura desktop Calendar view displaying scheduled work and dated Markdown tasks across a month grid',
					caption:
						'Noura’s built-in Calendar plugin replaces #calendarRoot templates and custom task scripts with native month, week, and day views over plain Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Choose Noura to leave SQLite document.db behind for plain Markdown folders, a clean MIT Rust desktop UI, MIT self-hosted E2EE sync, built-in Tasks/Projects/Calendar/Transcription, and local Orbs.',
			'Choose SiYuan or BookStack if a self-hosted browser web UI is non-negotiable, or Obsidian and Anytype if iOS and Android apps matter most today.',
			'Export from TriliumNext as Markdown (ZIP) into a test folder first, keeping in mind that cloned notes duplicate and custom JS widgets need native replacements.',
		],
		relatedLinks: [
			{
				label: 'Self-host encrypted Markdown sync on a $5 VPS',
				href: '/blog/self-host-end-to-end-encrypted-markdown-sync/',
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
				question: 'Is Trilium Notes still maintained in 2026?',
				answer:
					'The original upstream repository went into maintenance and was succeeded in June 2025 by TriliumNext/Trilium under the AGPL-3.0 license. TriliumNext is actively maintained, though it still stores everything in SQLite document.db, keeps client and server sync version-locked, and lacks an official iOS app.',
			},
			{
				question: 'Which Trilium alternative offers MIT self-hosted sync without a database lock-in?',
				answer:
					'Noura stores all notes, tasks, projects, calendar records, and transcripts as plain Markdown files inside a normal folder (using SQLite strictly as a disposable search cache) and ships both its Rust desktop app and end-to-end encrypted sync server under the MIT license.',
			},
			{
				question: 'What is the best Trilium alternative if I need a self-hosted web interface?',
				answer:
					'SiYuan is the closest personal knowledge-base match because its AGPL-3.0 Docker image serves a full browser UI with block transclusion and SQL queries. BookStack is the better MIT choice if you want a structured, easy-to-host documentation wiki across desktop and mobile browsers.',
			},
			{
				question: 'Can I replace Trilium’s #calendarRoot Day Notes and task scripts without coding?',
				answer:
					'Yes. In Noura, built-in WebAssembly plugins for Tasks (Today, Next 7 days, All, My lists), Projects (Board, List, Files), and Calendar (month, week, day) work out of the box on plain Markdown files with no JavaScript scripting or template maintenance.',
			},
			{
				question: 'How do I migrate notes out of TriliumNext’s document.db?',
				answer:
					'Right-click your root note or a specific subtree in TriliumNext and export it as Markdown (ZIP). Unzip the result into a normal folder to open directly in Noura or Obsidian; review any cloned notes that exported into multiple folders and replace custom JS widgets with native plugins.',
			},
		],
	},
	fr: {
		slug: 'best-trilium-notes-alternatives',
		title: 'Les 7 meilleures alternatives à Trilium Notes en 2026',
		metaTitle: '7 alternatives à Trilium Notes en 2026 | Noura',
		description:
			'Comparez les 7 meilleures alternatives à Trilium Notes et TriliumNext en 2026 : fichiers Markdown, auto-hébergement E2EE, tâches natives et agents IA.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '10 min de lecture',
		author: 'L’équipe Noura',
		lead: 'TriliumNext a repris le flambeau de Trilium Notes sous licence AGPL-3.0 en juin 2025, en préservant son arborescence infinie, le clonage de notes, le ciblage de branches, l’éditeur CKEditor 5, les notes quotidiennes #calendarRoot et l’interface web auto-hébergée gratuite. Pourtant, beaucoup d’auto-hébergeurs cherchent des alternatives à Trilium Notes en 2026 : tout reste enfermé dans le fichier SQLite document.db, la synchronisation verrouille les versions client et serveur ensemble, et les tâches exigent encore modèles et scripts JavaScript. Voici sept remplacements solides et leurs compromis.',
		heroVisual: {
			src: '/blog/best-trilium-notes-alternatives-fr.webp',
			alt: 'Visuel comparatif des 7 meilleures alternatives à Trilium Notes en 2026 avec Noura, Obsidian, SiYuan, Joplin, Logseq, Anytype et BookStack',
			caption:
				'Sept alternatives libres ou locales à Trilium Notes comparées sur le stockage, l’auto-hébergement, les tâches et la pérennité des fichiers.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-people-leave-trilium',
				heading: 'Pourquoi des auto-hébergeurs quittent TriliumNext en 2026',
				paragraphs: [
					'TriliumNext/Trilium mérite son succès auprès des amateurs de bases de connaissances profondes. Rares sont les logiciels libres qui permettent de cloner une même note dans trois branches d’un arbre infini, d’isoler une sous-branche de travail, d’écrire dans CKEditor 5, d’organiser un journal sous #calendarRoot et d’ouvrir le tout dans n’importe quel navigateur via un conteneur Docker gratuit.',
					'Les départs tiennent à des choix d’architecture difficiles à corriger sans tout réécrire. D’abord, chaque note, relation et pièce jointe vit dans une base SQLite unique nommée document.db. Impossible de parcourir de vrais fichiers Markdown sur votre disque, de faire des diffs Git propres, d’éditer une note dans Neovim ou d’y brancher des outils externes sans passer par un export.',
					'La synchronisation et le suivi quotidien ajoutent d’autres irritants. Client et serveur auto-hébergé doivent tourner exactement sur la même version pour synchroniser, ce qui bloque les mises à jour désynchronisées. Il n’existe aucun gestionnaire de tâches officiel sans bricoler des modèles et scripts JS, alors que les refontes rapides du projet ont cassé d’anciens scripts utilisateurs. L’interface reste utilitaire, l’application Android Capacitor ne synchronise pas en arrière-plan et aucune application iOS officielle n’existe.',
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
				id: 'quick-comparison',
				heading: 'Comparatif des 7 alternatives à Trilium Notes',
				paragraphs: [
					'Ceux qui utilisent Trilium tiennent généralement à l’auto-hébergement libre, à une structure riche ou au contrôle hors ligne de leurs données. Ces sept outils arbitrent différemment ces trois priorités.',
				],
				table: {
					headers: ['Outil', 'Stockage et auto-hébergement', 'Idéal pour'],
					rows: [
						[
							'Noura',
							'Dossier .md ordinaire (cache SQLite jetable) ; serveur E2EE MIT auto-hébergeable (SQLite ou PostgreSQL)',
							'Espace Rust natif soigné avec Tâches, Projets, Calendrier, Transcription et Orbs',
						],
						[
							'Obsidian',
							'Coffre .md ordinaire ; pas de serveur de synchro officiel (Git/Syncthing ou Obsidian Sync payant)',
							'Bases de connaissances personnelles exigeant liens, mobile iOS/Android et 2 000+ modules',
						],
						[
							'SiYuan',
							'Fichiers blocs JSON .sy ; interface web Docker AGPL-3.0 + licence PRO unique pour synchro S3/WebDAV',
							'Auto-hébergeurs voulant une interface web proche de Trilium avec transclusion par blocs',
						],
						[
							'Joplin',
							'SQLite local + fichiers UUID ; synchro E2EE gratuite via WebDAV, Nextcloud, S3 ou Joplin Server',
							'Carnets chiffrés libres sur ordinateur, iOS et Android avec cibles de synchro souples',
						],
						[
							'Logseq',
							'Logseq OG (.md, maintenance) ou Logseq DB (SQLite + Markdown Mirror) ; pas d’interface web',
							'Prise de notes en puces quotidiennes avec propriétés typées et supertags',
						],
						[
							'Anytype',
							'Base d’objets locale chiffrée ; P2P local gratuit ou pile Docker any-sync auto-hébergée',
							'Graphes d’objets typés et relations avec applis mobiles et chiffrement local E2EE',
						],
						[
							'BookStack',
							'Base MySQL serveur ; appli web Docker/PHP sous licence MIT avec authentification intégrée',
							'Wiki hiérarchique auto-hébergé consultable depuis tout navigateur fixe ou mobile',
						],
					],
				},
			},
			{
				id: 'noura',
				heading: '1. Noura : dossiers Markdown ordinaires, synchro E2EE MIT et Orbs intégrés',
				paragraphs: [
					'Noura renverse le modèle de stockage de Trilium. Chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et conversation IA vit comme un fichier Markdown ordinaire dans un dossier classique sur votre disque. Le fichier local index.sqlite sert uniquement de cache de recherche jetable : supprimez-le à tout moment, Noura reconstruit exactement le même espace depuis vos fichiers.',
					'L’application de bureau est écrite en Rust natif avec egui pour macOS, Windows et Linux sous licence MIT. L’interface démarre plus vite et reste plus sobre que les applications Electron. Côté auto-hébergement, Noura publie un serveur officiel de synchronisation chiffrée de bout en bout sous licence MIT : un seul binaire Rust tourne sur SQLite sur un VPS à 5 $ ou passe à PostgreSQL et au stockage S3, sans jamais détenir les clés de déchiffrement. Une synchronisation hébergée E2EE existe aussi : Gratuit (100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois annuel ou 5 $/mois mensuel pour 1 Go) et Plus (8 $/mois annuel ou 10 $/mois mensuel pour 10 Go).',
					'Au lieu d’entretenir des modèles #calendarRoot et des scripts JavaScript pour gérer votre semaine, Noura fournit des extensions WebAssembly officielles activables par dossier : Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes), Projets (Tableau, Liste, Fichiers), Calendrier (vues mois, semaine et jour reliées aux tâches datées) ainsi que Dictée et Transcription de réunions hors ligne en local. Toutes tournent dans Wasmtime sur un SDK public Rust et TypeScript qui reste isolé et stable au fil des versions.',
					'Noura répond aussi au passage de 2026 vers les agents IA persistants de longue durée. Alors qu’OpenClaw tourne localement et que des agents sur VM infonuagiques comme Claude Duet, Grok Bot, Meta Muse et Manus gardent l’état sur des serveurs distants (avec des risques bien réels, puisque Manus a dû effacer des mois de données utilisateurs lors de sa séparation de Meta en 2026), Noura intègre ses agents persistants, les Orbs, directement dans votre dossier local. Chaque Orb suit des consignes Markdown, écrit sa mémoire en Markdown dans votre dossier, s’exécute sur horaire ou déclencheur, applique des mandats signés (Grants) et la règle des deux contre l’injection de prompt, avec vos clés API (BYOK), ChatGPT Plus/Pro ou Ollama en local.',
				],
				bullets: [
					'Points forts : vrais dossiers .md avec cache SQLite jetable, interface Rust native épurée, client et serveur E2EE auto-hébergeable sous licence MIT, Tâches, Projets, Calendrier, Transcription locale et Orbs intégrés.',
					'Limites : bureau uniquement pour l’instant sur macOS, Windows et Linux (pas encore d’interface web ni d’applis mobiles), des dossiers classiques ne reproduisent pas le clonage multiparent de Trilium et catalogue d’extensions plus récent.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'L’application Noura affichant une arborescence de fichiers Markdown ordinaires à côté d’une note ouverte',
					caption:
						'À l’opposé de document.db, Noura enregistre chaque note, tâche, projet et transcription sous forme de fichier Markdown ordinaire compatible avec Git et vos éditeurs.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'obsidian',
				heading: '2. Obsidian : coffre Markdown pur, rétro-liens et modules profonds',
				paragraphs: [
					'Obsidian offre aux anciens utilisateurs de Trilium de vrais fichiers texte Markdown sur disque, accompagnés d’applications iOS et Android mûres et d’un très grand catalogue d’extensions. Les propriétés, les rétro-liens, Canvas et Dataview couvrent une bonne part de l’organisation relationnelle que l’on construit avec les attributs Trilium.',
					'Pour les auto-hébergeurs attachés au code libre, Obsidian impose deux compromis nets. Le client et Obsidian Sync sont à code fermé, aucun serveur de synchronisation auto-hébergé officiel n’existe (il faut passer par Git, Syncthing ou des modules comme LiveSync), et les tâches ou calendriers exigent d’assembler des extensions tierces.',
				],
				bullets: [
					'Points forts : fichiers .md lisibles, applications iOS et Android mûres, plus de 2 000 modules communautaires, rétro-liens solides et synchro locale souple.',
					'Limites : application Electron et synchronisation à code fermé, pas de serveur auto-hébergé officiel ni d’interface web, et tâches/calendriers à monter par modules.',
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
				id: 'siyuan',
				heading: '3. SiYuan : PKM par blocs AGPL-3.0 avec interface web Docker',
				paragraphs: [
					'Si l’interface web auto-hébergée de Trilium et les liens internes fins comptent le plus pour vous, SiYuan est le cousin le plus proche. Publié sous licence AGPL-3.0, SiYuan fournit une image Docker officielle qui sert un espace complet dans le navigateur, en plus des applications bureau et mobile. Chaque paragraphe, titre ou liste possède un identifiant de bloc stable pour la transclusion, les rétro-liens, les requêtes SQL intégrées, les cartes mémoire et l’annotation PDF.',
					'Les limites touchent le format sur disque et la synchronisation. SiYuan stocke vos documents en fichiers blocs JSON .sy plutôt qu’en Markdown brut (avec un export Markdown propre), et l’activation de la synchronisation native S3 ou WebDAV demande un achat unique PRO autour de 64 à 96 $.',
				],
				bullets: [
					'Points forts : licence AGPL-3.0, interface web Docker auto-hébergée, transclusion par blocs et requêtes SQL, applications bureau et mobile, usage local gratuit.',
					'Limites : fichiers JSON .sy au lieu de .md bruts, déblocage payant PRO requis pour la synchro S3/WebDAV native et interface parfois dense.',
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
				id: 'joplin',
				heading: '4. Joplin : carnets chiffrés E2EE libres et cibles de synchro variées',
				paragraphs: [
					'Joplin remplace l’arborescence infinie et les scripts de Trilium par des carnets plus simples et une synchronisation multiplateforme souple. Vous pouvez connecter Joplin à Nextcloud, WebDAV, S3, Dropbox, OneDrive ou Joplin Server, et synchroniser ordinateur, iOS et Android sans qu’un écart de version mineur ne bloque tout.',
					'Joplin conserve cependant plusieurs limites proches de Trilium : les notes résident dans SQLite avec des fichiers de synchro nommés par UUID plutôt que des dossiers Markdown lisibles, l’interface Electron date un peu et les tâches restent des cases à cocher basiques.',
				],
				bullets: [
					'Points forts : logiciel libre, chiffrement E2EE gratuit sur WebDAV, Nextcloud, S3 ou Dropbox, applications iOS et Android mûres et capture web fiable.',
					'Limites : SQLite local et fichiers UUID opaques, pas de clonage de notes ni de ciblage de branche, interface Electron datée et suivi de tâches limité.',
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
				id: 'logseq',
				heading: '5. Logseq : outliner libre avec propriétés typées',
				paragraphs: [
					'Ceux qui s’appuyaient surtout sur les notes quotidiennes #calendarRoot et les attributs promus de Trilium apprécient souvent le journal quotidien et les blocs hiérarchiques de Logseq. Dans Logseq DB (la branche SQLite issue de la scission de juillet 2026), les supertags et propriétés typées permettent de structurer des requêtes sans écrire de scripts JavaScript.',
					'Il faut toutefois bien mesurer l’impact de cette scission de juillet 2026. Logseq OG garde des dossiers Markdown directs mais passe en maintenance sans nouvelles fonctions. Logseq DB revient à une base SQLite accompagnée d’un miroir Markdown unidirectionnel (Markdown Mirror), et Logseq ne propose aucune interface web auto-hébergée comme TriliumNext.',
				],
				bullets: [
					'Points forts : licence AGPL, journal quotidien et hiérarchie en puces rapides, liens bidirectionnels et supertags/propriétés typées dans Logseq DB.',
					'Limites : Logseq OG figé en maintenance pendant que Logseq DB passe sur SQLite ; pas d’interface web auto-hébergée et édition moins naturelle pour les longs textes.',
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
				heading: '6. Anytype : graphe d’objets chiffré local avec option auto-hébergée',
				paragraphs: [
					'Anytype parle aux utilisateurs de Trilium qui modélisent livres, contacts, projets et fiches de recherche avec des attributs et relations. Tout est un objet typé aux mises en page personnalisables, stocké localement avec chiffrement de bout en bout. La synchronisation fonctionne gratuitement en pair-à-pair sur réseau local, avec applications bureau, iOS et Android plus 100 Mo de sauvegarde distante chiffrée.',
					'Il est possible d’auto-héberger la pile officielle any-sync via Docker Compose, même si elle reste nettement plus lourde que le conteneur unique de Trilium : elle orchestre MongoDB, Redis, un stockage S3 et plusieurs nœuds (des paquets communautaires tout-en-un allègent ce déploiement). Comme Trilium, Anytype ne travaille pas sur un dossier Markdown lisible sur disque, et ses clients emploient une licence à code source visible plutôt qu’une licence libre OSI.',
				],
				bullets: [
					'Points forts : objets typés et relations poussés, chiffrement E2EE local, synchro P2P locale gratuite, applications bureau, iOS et Android, et serveur any-sync auto-hébergeable.',
					'Limites : base locale d’objets au lieu de fichiers .md lisibles, licence client à code source visible et pile officielle multi-conteneurs lourde à administrer.',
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
				id: 'bookstack',
				heading: '7. BookStack : wiki hiérarchique auto-hébergé sous licence MIT',
				paragraphs: [
					'Si vous utilisiez surtout TriliumNext comme wiki personnel ou documentation d’équipe accessible dans le navigateur, BookStack constitue le remplacement libre le plus direct. Sous licence MIT, BookStack range tout dans une hiérarchie claire à quatre niveaux (Étagères, Livres, Chapitres et Pages) qui garde de grosses bases propres sans scripts ni modules.',
					'Le déploiement sur un petit VPS tient dans un Docker Compose simple avec PHP et MySQL, authentification intégrée (sans serveur OIDC externe obligatoire) et éditeur WYSIWYG ou Markdown au choix. BookStack reste en revanche une application web côté serveur adossée à MySQL, sans client bureau hors ligne, sans chiffrement E2EE côté client et sans tâches personnelles ni agents IA.',
				],
				bullets: [
					'Points forts : vraie licence MIT, hiérarchie Étagères/Livres/Chapitres/Pages claire, déploiement Docker simple avec authentification intégrée, éditeurs WYSIWYG et Markdown, et interface mobile propre dans le navigateur.',
					'Limites : dépend d’un serveur actif (pas d’application bureau hors ligne), stockage MySQL plutôt que fichiers .md locaux, pas de chiffrement E2EE et pas de tâches ni d’IA intégrées.',
				],
				figure: {
					src: '/blog/apps/bookstack.webp',
					alt: 'Interface wiki web de BookStack montrant la navigation par livre, une page formatée, l’historique et les actions',
					caption:
						'Vue web de BookStack avec navigation hiérarchique du livre à gauche, page documentaire au centre, révisions et permissions à droite.',
					width: 1920,
					height: 1049,
				},
			},
			{
				id: 'migrating-off-trilium',
				heading: 'Sortir de document.db sans casser votre organisation',
				paragraphs: [
					'Comme TriliumNext regroupe tout dans document.db, commencez par exporter votre racine ou une sous-branche depuis le menu de Trilium au format Markdown (ZIP). Trilium génère des sous-dossiers qui reflètent votre arborescence avec les images et pièces jointes associées.',
					'Gardez deux détails en tête lors du nettoyage : une note clonée dans plusieurs branches est dupliquée en plusieurs fichiers lors de l’export, et les scripts JavaScript ou widgets de relations propres à Trilium ne se convertissent pas automatiquement. Décompressez l’archive dans un dossier normal sur votre ordinateur, ouvrez-le dans Noura ou Obsidian sans supprimer document.db, puis vérifiez liens et pièces jointes avant d’éteindre votre ancien serveur.',
					'Si vous utilisiez #calendarRoot et des scripts JS maison pour suivre vos tâches dans Trilium, Noura vous dispense de maintenir ce code. Activer les extensions intégrées Tâches et Calendrier vous donne des vues mois, semaine et jour directement reliées aux tâches datées en Markdown dans le même dossier.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Vue Calendrier de Noura affichant les tâches datées en Markdown sur une grille mensuelle',
					caption:
						'L’extension Calendrier intégrée de Noura remplace les modèles #calendarRoot et scripts de tâches par des vues natives mois, semaine et jour sur fichiers Markdown.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Choisissez Noura pour quitter SQLite document.db vers de vrais dossiers Markdown, une interface Rust MIT soignée, la synchro E2EE MIT auto-hébergée, Tâches/Projets/Calendrier/Transcription intégrés et les Orbs locaux.',
			'Choisissez SiYuan ou BookStack si une interface web auto-hébergée est indispensable, ou Obsidian et Anytype si les applications iOS et Android comptent avant tout aujourd’hui.',
			'Exportez d’abord depuis TriliumNext en Markdown (ZIP) vers un dossier de test, en sachant que les notes clonées se dupliquent et que les widgets JS maison demandent des équivalents natifs.',
		],
		relatedLinks: [
			{
				label: 'Auto-héberger la synchro Markdown chiffrée sur un VPS à 5 $',
				href: '/fr/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Pourquoi SQLite reste un cache jetable dans Noura',
				href: '/fr/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Isoler les agents IA avec la règle des deux',
				href: '/fr/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: 'Trilium Notes est-il encore maintenu en 2026 ?',
				answer:
					'Le dépôt d’origine est passé en maintenance et a été repris en juin 2025 par TriliumNext/Trilium sous licence AGPL-3.0. TriliumNext reste actif, mais conserve le stockage unique SQLite document.db, le verrouillage de version client/serveur pour la synchronisation et l’absence d’application iOS officielle.',
			},
			{
				question:
					'Quelle alternative à Trilium offre une synchro auto-hébergée MIT sans enfermement en base ?',
				answer:
					'Noura enregistre toutes vos notes, tâches, projets, entrées de calendrier et transcriptions en fichiers Markdown ordinaires dans un dossier classique (SQLite ne servant que de cache de recherche jetable) et publie son client Rust comme son serveur de synchronisation chiffré sous licence MIT.',
			},
			{
				question:
					'Quelle est la meilleure alternative à Trilium si je veux une interface web auto-hébergée ?',
				answer:
					'SiYuan est l’équivalent le plus proche pour une base personnelle grâce à son image Docker AGPL-3.0 qui sert un espace complet dans le navigateur avec transclusion par blocs et requêtes SQL. BookStack convient mieux sous licence MIT si vous cherchez un wiki structuré simple à héberger.',
			},
			{
				question:
					'Puis-je remplacer les notes quotidiennes #calendarRoot et les scripts de tâches sans coder ?',
				answer:
					'Oui. Dans Noura, les extensions WebAssembly intégrées Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes), Projets (Tableau, Liste, Fichiers) et Calendrier (mois, semaine, jour) fonctionnent d’emblée sur vos fichiers Markdown sans script JavaScript ni modèle à entretenir.',
			},
			{
				question: 'Comment migrer mes notes hors de document.db dans TriliumNext ?',
				answer:
					'Faites un clic droit sur votre note racine ou une sous-branche dans TriliumNext puis exportez au format Markdown (ZIP). Décompressez l’archive dans un dossier ordinaire pour l’ouvrir directement dans Noura ou Obsidian, vérifiez les notes clonées dupliquées et remplacez vos widgets JS par des extensions natives.',
			},
		],
	},
	es: {
		slug: 'best-trilium-notes-alternatives',
		title: 'Las 7 mejores alternativas a Trilium Notes en 2026',
		metaTitle: '7 mejores alternativas a Trilium Notes en 2026 | Noura',
		description:
			'Compara las 7 mejores alternativas a Trilium Notes y TriliumNext en 2026 para autoalojamiento con archivos Markdown, interfaz limpia, tareas nativas y agentes IA.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '10 min de lectura',
		author: 'Equipo de Noura',
		lead: 'TriliumNext revivió Trilium Notes bajo mantenimiento activo AGPL-3.0 en junio de 2025, conservando su árbol infinito de notas, la clonación, el enfoque de ramas, CKEditor 5, las notas diarias #calendarRoot y su interfaz web autoalojada gratuita. Incluso con esas mejoras, muchos usuarios que autoalojan buscan alternativas a Trilium Notes en 2026 porque todo sigue encerrado en el SQLite document.db, las versiones de cliente y servidor van atadas al milímetro y las tareas diarias siguen exigiendo plantillas y scripts propios. Aquí tienes siete alternativas sólidas y sus concesiones.',
		heroVisual: {
			src: '/blog/best-trilium-notes-alternatives-es.webp',
			alt: 'Tarjeta comparativa de las 7 mejores alternativas a Trilium Notes en 2026 con Noura, Obsidian, SiYuan, Joplin, Logseq, Anytype y BookStack',
			caption:
				'Siete alternativas abiertas o locales a Trilium Notes comparadas en almacenamiento de archivos, autoalojamiento, tareas y portabilidad a largo plazo.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-people-leave-trilium',
				heading:
					'Por qué muchos usuarios de autoalojamiento buscan salir de TriliumNext en 2026',
				paragraphs: [
					'TriliumNext/Trilium sigue siendo una de las mejores herramientas abiertas para el pensamiento jerárquico profundo. Pocas aplicaciones permiten clonar la misma nota en tres ramas de un árbol infinito, aislar una subrama para enfocarte en ella, redactar páginas enriquecidas en CKEditor 5, organizar registros diarios bajo #calendarRoot y abrir toda la base desde cualquier navegador mediante un contenedor Docker gratuito.',
					'La gente sale de Trilium por motivos de arquitectura que las actualizaciones no corrigen fácilmente. Primero, cada nota, relación y archivo adjunto vive dentro de un único archivo SQLite llamado document.db. No puedes explorar archivos Markdown planos en tu sistema de archivos, hacer diffs en Git, editar una nota en Neovim ni apuntar herramientas externas a una carpeta legible sin exportar antes.',
					'La sincronización y el flujo diario suman más roce. La sincronización entre escritorio y móvil exige que cliente y servidor autoalojado coincidan exactamente en versión, así que actualizar un lado detiene la sincronización hasta actualizar el otro. TriliumNext carece de gestor oficial de tareas o tableros de proyectos salvo que armes plantillas y scripts en JavaScript, y varias refactorizaciones rápidas han roto scripts comunitarios antiguos. La interfaz de escritorio sigue siendo utilitaria, la app Android en Capacitor no sincroniza en segundo plano y todavía no existe app oficial para iOS.',
				],
				figure: {
					src: '/blog/apps/trilium.webp',
					alt: 'Interfaz de escritorio de TriliumNext con el árbol jerárquico de notas, editor de texto enriquecido, tabla de contenidos y vista móvil',
					caption:
						'Interfaz de escritorio de TriliumNext con árbol plegable de notas, editor de texto enriquecido, tabla de contenidos a la derecha y diseño web móvil.',
					width: 1920,
					height: 1315,
				},
			},
			{
				id: 'quick-comparison',
				heading: 'Cómo se comparan las 7 alternativas a Trilium Notes',
				paragraphs: [
					'Quienes usan Trilium suelen valorar al menos uno de estos tres pilares: autoalojamiento abierto, estructura profunda o control de sus datos sin conexión. Estas siete herramientas equilibran esas prioridades de maneras distintas.',
				],
				table: {
					headers: [
						'Herramienta',
						'Almacenamiento y autoalojamiento',
						'Ideal para',
					],
					rows: [
						[
							'Noura',
							'Carpeta .md simple (caché SQLite desechable); sincronización E2EE autoalojada MIT (SQLite o PostgreSQL)',
							'Espacio nativo en Rust limpio con Tareas, Proyectos, Calendario, Transcripción y Orbs',
						],
						[
							'Obsidian',
							'Bóveda .md simple; sin servidor oficial autoalojado (Git/Syncthing u Obsidian Sync de pago)',
							'Bases personales profundas que necesitan enlaces inversos, apps móviles y más de 2000 plugins',
						],
						[
							'SiYuan',
							'Archivos locales JSON .sy; interfaz web Docker AGPL-3.0 + licencia PRO de pago para sincronización S3/WebDAV',
							'Autoalojamiento que busca una interfaz web tipo Trilium con transclusión por bloques',
						],
						[
							'Joplin',
							'SQLite local + archivos UUID; E2EE gratis en WebDAV, Nextcloud, S3 o Joplin Server',
							'Libretas abiertas con E2EE en escritorio, iOS y Android con destinos flexibles',
						],
						[
							'Logseq',
							'Logseq OG (.md, mantenimiento) o Logseq DB (SQLite + Markdown Mirror); sin interfaz web',
							'Esquemas en viñetas diarias con propiedades tipadas y superetiquetas similares a los atributos de Trilium',
						],
						[
							'Anytype',
							'Base local cifrada de objetos; P2P gratis en red local o pila Docker any-sync autoalojada',
							'Grafos de objetos tipados y relaciones con apps móviles y E2EE local primero',
						],
						[
							'BookStack',
							'Base MySQL en servidor; app web Docker/PHP bajo MIT con autenticación integrada',
							'Documentación jerárquica autoalojada accesible desde cualquier navegador de escritorio o móvil',
						],
					],
				},
			},
			{
				id: 'noura',
				heading:
					'1. Noura: carpetas Markdown simples, autoalojamiento E2EE MIT y Orbs integrados',
				paragraphs: [
					'Noura da la vuelta al modelo de base de datos de Trilium. Cada nota, tarea, ficha de proyecto, evento de calendario, transcripción de reunión y chat de IA vive como un archivo Markdown normal dentro de una carpeta corriente en tu disco. Noura mantiene un index.sqlite local estrictamente como caché de búsqueda desechable: bórralo en cualquier momento y Noura reconstruye exactamente el mismo espacio desde tus archivos.',
					'La aplicación de escritorio está escrita de forma nativa en Rust con egui para macOS, Windows y Linux bajo licencia MIT. Arranca más rápido y resulta más limpia que las apps Electron. Para autoalojar, obtienes un servidor oficial de sincronización E2EE bajo licencia MIT en un único binario Rust que corre sobre SQLite en un VPS de $5 o escala a PostgreSQL y almacenamiento compatible con S3, sin que el servidor tenga jamás las claves de descifrado. También hay sincronización E2EE alojada con un plan Gratis (100 MB, 1 espacio, hasta 4 miembros), Standard ($4/mes anual o $5 mensual por 1 GB) y Plus ($8/mes anual o $10 mensual por 10 GB).',
					'En vez de armar plantillas #calendarRoot y scripts JavaScript para organizar el día, Noura trae plugins WebAssembly oficiales activables por carpeta: Tareas (Hoy, Próximos 7 días, Todas y Mis listas), Proyectos (Tablero, Lista y Archivos), Calendario (mes, semana y día vinculados a tareas fechadas) y Dictado y Transcripción de reuniones locales sin conexión. Como los plugins corren dentro de Wasmtime sobre un SDK público en Rust y TypeScript, tus flujos personalizados quedan aislados y no se rompen con cada actualización.',
					'Noura también responde al cambio de 2026 desde ventanas simples de chat IA hacia agentes persistentes. Mientras herramientas como OpenClaw corren en local y agentes en máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus guardan el estado en servidores ajenos (donde Manus tuvo que borrar meses de datos durante su cierre en Meta en 2026), Noura integra agentes persistentes llamados Orbs directamente en tu carpeta Markdown. Los Orbs usan instrucciones y memoria persistente en Markdown, corren por horario o disparadores, aplican Grants acotados y la Regla de Dos contra inyecciones de prompts, y trabajan con claves API BYOK, ChatGPT Plus/Pro o modelos locales Ollama.',
				],
				bullets: [
					'Ventajas: carpeta .md simple con caché SQLite desechable, interfaz nativa limpia en Rust, cliente y servidor E2EE autoalojado MIT, Tareas, Proyectos, Calendario, Transcripción sin conexión y Orbs integrados.',
					'Inconvenientes: solo escritorio hoy en macOS, Windows y Linux (sin interfaz web oficial ni apps móviles todavía), las carpetas estándar no replican la clonación multipadre de Trilium y catálogo de plugins más joven.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Aplicación de escritorio de Noura mostrando un árbol limpio de carpetas con archivos Markdown simples junto a una nota abierta',
					caption:
						'A diferencia de document.db, Noura guarda cada nota, tarea, proyecto y transcripción como un archivo Markdown normal dentro de una carpeta que puedes abrir, respaldar o versionar en Git.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'obsidian',
				heading:
					'2. Obsidian: bóveda Markdown simple con plugins profundos y enlaces inversos',
				paragraphs: [
					'Obsidian ofrece a antiguos usuarios de Trilium propiedad directa en archivos Markdown de texto plano junto con un ecosistema enorme de plugins y apps maduras para iOS y Android. Propiedades, enlaces inversos, Canvas y Dataview cubren gran parte de la potencia relacional que la gente aprovecha en los atributos de Trilium.',
					'Para quienes eligieron Trilium porque es código abierto y gratis para correr en servidor propio, Obsidian introduce fricción. Tanto el cliente de escritorio como Obsidian Sync son de código cerrado, no hay servidor oficial autoalojado (dependes de Git, Syncthing o plugins comunitarios como LiveSync) y las vistas de tareas o calendario exigen plugins de terceros.',
				],
				bullets: [
					'Ventajas: archivos .md legibles, apps maduras en iOS y Android, más de 2000 plugins comunitarios, buenos enlaces inversos y opciones locales flexibles de sincronización.',
					'Inconvenientes: app Electron y servicio Sync de código cerrado, sin servidor oficial autoalojado, sin interfaz web integrada y tareas/calendario montados a mano con plugins.',
				],
				figure: {
					src: '/blog/apps/obsidian.webp',
					alt: 'Interfaz de escritorio de Obsidian en modo oscuro con árbol de archivos, nota Markdown, vista de grafo y menciones enlazadas',
					caption:
						'Obsidian en modo oscuro con barra lateral de archivos y etiquetas, nota Markdown abierta junto a la vista de grafo y paneles de esquema y enlaces inversos a la derecha.',
					width: 1920,
					height: 1018,
				},
			},
			{
				id: 'siyuan',
				heading:
					'3. SiYuan: PKM por bloques AGPL-3.0 con interfaz web autoalojada en Docker',
				paragraphs: [
					'Si la interfaz web autoalojada y las referencias internas profundas de Trilium son tus requisitos principales, SiYuan es la alternativa estructural más cercana. Bajo AGPL-3.0, SiYuan corre en un contenedor Docker oficial que sirve un espacio completo en el navegador, junto con apps nativas de escritorio y móvil. Cada párrafo, encabezado y elemento de lista recibe un identificador estable de bloque para transclusión, enlaces inversos, consultas SQL incrustadas, tarjetas de repaso y anotación de PDF.',
					'SiYuan guarda los documentos como archivos estructurados de bloques JSON .sy en vez de Markdown simple (aunque exporta Markdown estándar limpio), y activar la sincronización nativa multidispositivo vía S3 o WebDAV requiere un pago único PRO de unos $64 a $96.',
				],
				bullets: [
					'Ventajas: código abierto AGPL-3.0, interfaz web autoalojada en Docker, transclusión por bloques y consultas SQL, apps de escritorio y móvil, y uso local sin conexión gratis.',
					'Inconvenientes: guarda notas en archivos JSON .sy en vez de .md planos, la sincronización nativa S3/WebDAV exige licencia PRO de pago y la interfaz puede sentirse recargada.',
				],
				figure: {
					src: '/blog/apps/siyuan.webp',
					alt: 'Interfaces de escritorio y móvil de SiYuan mostrando documentos en pestañas, esquema, editor de bloques, grafo y enlaces inversos',
					caption:
						'SiYuan con documentos en pestañas, árbol y esquema a la izquierda, editor de bloques al centro, grafo y enlaces inversos a la derecha y vista móvil oscura.',
					width: 1920,
					height: 1116,
				},
			},
			{
				id: 'joplin',
				heading:
					'4. Joplin: libretas abiertas con E2EE y destinos flexibles de sincronización',
				paragraphs: [
					'Joplin cambia el árbol infinito con clonación y el motor de scripts de Trilium por libretas más sencillas y sincronización E2EE multiplataforma confiable. Puedes conectarlo a Nextcloud, WebDAV, S3, Dropbox, OneDrive o un Joplin Server autoalojado, y sincronizar entre escritorio, iOS y Android sin que cada actualización menor rompa el acoplamiento cliente-servidor.',
					'Aun así, Joplin comparte varios puntos débiles clásicos de Trilium: las notas viven en SQLite local con archivos de sincronización con nombres UUID en lugar de carpetas Markdown legibles, la interfaz Electron se ve anticuada y las tareas siguen siendo notas simples con casilla.',
				],
				bullets: [
					'Ventajas: código abierto, E2EE gratuito del lado del cliente sobre WebDAV, Nextcloud, S3 o Dropbox, apps maduras de iOS y Android y recortador web confiable.',
					'Inconvenientes: almacenamiento SQLite local con archivos UUID opacos, sin clonación ni enfoque infinito de notas, interfaz Electron anticuada y vistas limitadas de tareas o proyectos.',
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
				id: 'logseq',
				heading: '5. Logseq: editor de esquemas abierto con propiedades tipadas',
				paragraphs: [
					'Quienes dependían mucho de #calendarRoot Day Notes y atributos promovidos en Trilium suelen conectar bien con el flujo de diarios y bloques de Logseq. En Logseq DB (la rama sobre SQLite surgida de la división de julio de 2026), las superetiquetas y propiedades tipadas permiten consultas estructuradas sin escribir plantillas en JavaScript.',
					'Antes de cambiar, sopesa bien la división de julio de 2026. Logseq OG mantiene carpetas directas de Markdown en disco, pero quedó en modo de mantenimiento sin funciones nuevas. Logseq DB vuelve a una base de datos SQLite con un Markdown Mirror unidireccional opcional, y Logseq no ofrece interfaz web autoalojada como TriliumNext.',
				],
				bullets: [
					'Ventajas: código abierto AGPL, diario rápido y esquema por bloques, enlaces bidireccionales y superetiquetas/propiedades tipadas en Logseq DB.',
					'Inconvenientes: Logseq OG (Markdown plano) está en mantenimiento mientras Logseq DB usa SQLite; sin interfaz web autoalojada y formato poco natural para prosa extensa.',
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
					'6. Anytype: grafo local de objetos con E2EE y sincronización autoalojable',
				paragraphs: [
					'Anytype atrae a quienes construían en Trilium atributos personalizados, relaciones y plantillas para modelar libros, personas, proyectos y notas de investigación. Todo es un objeto tipado con vistas personalizables, guardado localmente con cifrado de extremo a extremo del lado del cliente. Los dispositivos sincronizan gratis punto a punto en red local, con apps de escritorio, iOS y Android más 100 MB de respaldo remoto cifrado.',
					'Para autoalojar existe la pila oficial any-sync en Docker Compose en lugar de los servidores de Anytype, aunque resulta mucho más pesada que el contenedor único de Trilium porque coordina MongoDB, Redis, almacenamiento S3 y varios nodos de sincronización (existen paquetes comunitarios en un solo contenedor que simplifican un poco el despliegue). Igual que Trilium, Anytype no expone una carpeta Markdown simple en disco, y sus clientes de escritorio y móvil usan licencia de código visible y no código abierto OSI.',
				],
				bullets: [
					'Ventajas: objetos tipados y relaciones potentes, E2EE local primero, sincronización P2P gratis en red local, apps de escritorio e iOS/Android y backend any-sync autoalojable.',
					'Inconvenientes: almacén local binario/SQLite en vez de archivos .md simples, cliente bajo licencia de código visible y pila oficial autoalojada pesada con varios contenedores.',
				],
				figure: {
					src: '/blog/apps/anytype.webp',
					alt: 'Interfaz de escritorio de Anytype mostrando un conjunto en vista galería y una tarjeta de objeto abierta con propiedades tipadas y etiquetas',
					caption:
						'Anytype mostrando una vista galería de un conjunto de plantas detrás de una página de objeto estructurada con relaciones tipadas y etiquetas.',
					width: 1878,
					height: 1048,
				},
			},
			{
				id: 'bookstack',
				heading:
					'7. BookStack: wiki jerárquica autoalojada bajo MIT para el navegador',
				paragraphs: [
					'Si usabas TriliumNext principalmente como wiki personal autoalojada o manual de equipo desde el navegador, BookStack es el reemplazo abierto más limpio. Bajo licencia MIT, organiza el contenido en una jerarquía fija de cuatro niveles (Estantes, Libros, Capítulos y Páginas) que mantiene ordenadas las bases grandes sin requerir plugins ni scripts.',
					'Desplegar BookStack en un VPS pequeño toma una configuración sencilla de Docker Compose con PHP y MySQL, autenticación integrada (sin servidor OIDC externo obligatorio) y opción entre editor WYSIWYG o Markdown. Eso sí, BookStack es estrictamente una aplicación web en servidor respaldada por MySQL, sin app de escritorio local primero sin conexión, sin E2EE del lado del cliente y sin herramientas personales de tareas o agentes IA.',
				],
				bullets: [
					'Ventajas: verdadera licencia MIT, jerarquía clara de Estantes/Libros/Capítulos/Páginas, despliegue Docker sencillo con autenticación integrada, editores WYSIWYG y Markdown, y buen acceso web móvil.',
					'Inconvenientes: requiere servidor activo (sin app de escritorio sin conexión), almacenamiento en MySQL en vez de archivos .md locales, sin E2EE del lado del cliente y sin tareas ni flujos de IA.',
				],
				figure: {
					src: '/blog/apps/bookstack.webp',
					alt: 'Interfaz web de wiki BookStack mostrando navegación de libros, página de documentación formateada, detalles de revisión y acciones',
					caption:
						'Vista de navegador de BookStack con navegación jerárquica de libros a la izquierda, página de documentación al centro e historial de revisiones y permisos a la derecha.',
					width: 1920,
					height: 1049,
				},
			},
			{
				id: 'migrating-off-trilium',
				heading:
					'Cómo salir de document.db sin romper tu estructura de carpetas',
				paragraphs: [
					'Como TriliumNext guarda todo dentro de document.db, empieza exportando una subrama o tu árbol raíz completo desde el menú de Trilium como Markdown (ZIP). Trilium crea subcarpetas anidadas que reflejan tu árbol junto con las imágenes y adjuntos incrustados.',
					'Ten presentes dos detalles al revisar el resultado: las notas clonadas que viven en varias ramas se duplican como archivos separados al exportar, y los scripts JavaScript o widgets de relaciones propios de Trilium no se traducen automáticamente. Descomprime el archivo en una carpeta normal de tu equipo, pruébala en Noura u Obsidian sin borrar document.db y verifica enlaces y adjuntos antes de apagar tu servidor anterior.',
					'Si dependías de #calendarRoot Day Notes y widgets JS propios para seguir tareas en Trilium, Noura te permite retirar esos scripts por completo. Al activar los plugins integrados de Tareas y Calendario obtienes vistas de mes, semana y día conectadas directo a tareas Markdown con fecha dentro de la misma carpeta.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Vista de Calendario de escritorio de Noura mostrando trabajo programado y tareas Markdown con fecha en una cuadrícula mensual',
					caption:
						'El plugin integrado de Calendario de Noura reemplaza las plantillas #calendarRoot y los scripts personalizados de tareas con vistas nativas de mes, semana y día sobre archivos Markdown simples.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Elige Noura para dejar atrás SQLite document.db y pasar a carpetas Markdown simples, una interfaz nativa en Rust bajo MIT, sincronización E2EE autoalojada MIT, Tareas/Proyectos/Calendario/Transcripción integrados y Orbs locales.',
			'Elige SiYuan o BookStack si una interfaz web autoalojada en el navegador es innegociable, u Obsidian y Anytype si hoy las apps para iOS y Android son tu prioridad.',
			'Exporta primero desde TriliumNext como Markdown (ZIP) a una carpeta de prueba, recordando que las notas clonadas se duplican y los widgets JS requieren reemplazos nativos.',
		],
		relatedLinks: [
			{
				label: 'Autoaloja sincronización Markdown cifrada en un VPS de $5',
				href: '/es/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Por qué SQLite es una caché desechable en Noura',
				href: '/es/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Aislar agentes de IA con la Regla de Dos',
				href: '/es/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: '¿Sigue mantenido Trilium Notes en 2026?',
				answer:
					'El repositorio original pasó a mantenimiento y fue sucedido en junio de 2025 por TriliumNext/Trilium bajo licencia AGPL-3.0. TriliumNext tiene mantenimiento activo, aunque sigue guardando todo en SQLite document.db, mantiene acopladas las versiones de cliente y servidor al sincronizar y carece de app oficial para iOS.',
			},
			{
				question:
					'¿Qué alternativa a Trilium ofrece sincronización autoalojada MIT sin atadura a una base de datos?',
				answer:
					'Noura guarda todas tus notas, tareas, proyectos, registros de calendario y transcripciones como archivos Markdown simples dentro de una carpeta normal (usando SQLite solo como caché de búsqueda desechable) y publica tanto su app de escritorio en Rust como su servidor de sincronización cifrada bajo licencia MIT.',
			},
			{
				question:
					'¿Cuál es la mejor alternativa a Trilium si necesito una interfaz web autoalojada?',
				answer:
					'SiYuan es la coincidencia más cercana como base de conocimiento personal porque su imagen Docker AGPL-3.0 sirve una interfaz completa en el navegador con transclusión de bloques y consultas SQL. BookStack es la mejor opción bajo licencia MIT si buscas una wiki estructurada y fácil de alojar en navegadores de escritorio y móvil.',
			},
			{
				question:
					'¿Puedo reemplazar #calendarRoot Day Notes y los scripts de tareas de Trilium sin programar?',
				answer:
					'Sí. En Noura, los plugins WebAssembly integrados de Tareas (Hoy, Próximos 7 días, Todas, Mis listas), Proyectos (Tablero, Lista, Archivos) y Calendario (mes, semana, día) funcionan de serie sobre archivos Markdown simples sin mantener scripts JavaScript ni plantillas.',
			},
			{
				question:
					'¿Cómo migro notas fuera del archivo document.db de TriliumNext?',
				answer:
					'Haz clic derecho sobre tu nota raíz o una subrama concreta en TriliumNext y expórtala como Markdown (ZIP). Descomprime el resultado en una carpeta normal para abrirla directamente en Noura u Obsidian; revisa las notas clonadas que se hayan exportado en varias carpetas y sustituye los widgets JS por plugins nativos.',
			},
		],
	},
};
