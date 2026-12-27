import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'obsidian-vs-trilium',
		title:
			'Obsidian vs. Trilium Notes: Plain Markdown Files vs. a Self-Hosted Knowledge Tree',
		metaTitle: 'Obsidian vs. Trilium Notes (TriliumNext) in 2026 | Noura',
		description:
			'Compare Obsidian and Trilium Notes (TriliumNext) on storage format, cloning, self-hosted sync, tasks, mobile apps, and when Noura fits better.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Obsidian and Trilium Notes both attract people who want long-term control over a large personal knowledge base. They solve that problem in opposite ways: Obsidian stores plain Markdown files in a local folder behind a closed-source client, while TriliumNext (the active AGPL-3.0 continuation of Trilium Notes) stores an infinite, cloneable note tree inside a single SQLite database with a built-in self-hosted sync server and web UI.',
		heroVisual: {
			src: '/blog/obsidian-vs-trilium.webp',
			alt: 'Visual comparison of Obsidian local Markdown vaults and Trilium Notes self-hosted knowledge trees',
			caption:
				'Obsidian prioritizes plain Markdown files and a huge plugin ecosystem; TriliumNext prioritizes an open-source hierarchy with built-in self-hosted sync.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'storage-and-architecture',
				heading: 'Plain Markdown folders vs. a single SQLite database',
				paragraphs: [
					'Every other difference between Obsidian and Trilium Notes flows from how each app puts bytes on disk. Obsidian opens an ordinary folder of .md files. You can search the vault with ripgrep, batch-edit frontmatter in Python, open a file in VS Code or Vim, or track history with Git. If you stop using Obsidian tomorrow, your notes stay readable without an export step.',
					'Trilium Notes takes the database route. In June 2025, original creator @zadam transferred the zadam/trilium repository to TriliumNext/Trilium, which is now the active official continuation under AGPL-3.0. Every note, revision, attribute, relation, and attachment in TriliumNext lives inside one SQLite file named document.db.',
					'Putting everything in SQLite lets TriliumNext build features that plain folders struggle with, such as placing the exact same note in three places in your tree without duplicating it or running custom queries over promoted attributes. The trade-off hits as soon as you want to use external tools: you cannot grep your notes directly from a shell, edit them in another text editor, or review clean Git diffs without exporting first.',
				],
				diagram: {
					src: '/blog/diagrams/obsidian-vs-trilium-storage-en.webp',
					alt: 'Comparison of an Obsidian vault storing plain Markdown files versus TriliumNext storing all notes in a single document.db SQLite database',
					caption: 'Obsidian writes readable Markdown files to disk. TriliumNext stores every note inside document.db and keeps scheduled snapshots under backup/.',
					width: 1840,
					height: 820,
				},
			},
			{
				id: 'why-people-pick-triliumnext',
				heading: 'Why people pick TriliumNext over Obsidian',
				paragraphs: [
					'People who move from Obsidian to TriliumNext usually point to concrete capabilities that are awkward to replicate in a plain Markdown vault.',
					'The note tree is often the main draw. TriliumNext supports an infinite hierarchy with note cloning and hoisting. Cloning places one note under multiple parent branches at the same time; editing it in one branch updates every location because it is the same record. Hoisting focuses any subtree so it temporarily becomes the root of the sidebar, turning one project branch into a quiet workspace.',
					'Built-in self-hosted sync solves another common headache. Running the official TriliumNext Docker image gives you a free sync server and a full web UI out of the box. You can open your notes in a browser on a locked-down work laptop without installing desktop software or maintaining Syncthing and Git.',
					'Rich editing and journaling arrive ready to use as well. TriliumNext embeds CKEditor 5 for WYSIWYG formatting, tables, math, and canvases, alongside a built-in #calendarRoot Day Notes structure that generates year, month, and day entries automatically.',
					'For technical users, TriliumNext doubles as a scriptable personal platform under an open-source license. Promoted attributes, typed relations, the ETAPI REST interface, and inline JavaScript code notes let you build custom dashboards and trackers without paying for sync or trusting closed-source binaries.',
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
				id: 'why-people-pick-obsidian',
				heading: 'Where Obsidian pulls ahead',
				paragraphs: [
					'Obsidian stays ahead for anyone who values file longevity, mobile access, and a clean writing environment over built-in self-hosting.',
					'Plain Markdown vaults age well. Because files sit on your filesystem with no database wrapper, you can point coding agents, shell scripts, static site generators, or another editor at the same folder without writing an ETAPI client. Backlinks, quick switching, and graph views stay fast even across thousands of notes.',
					'Mobile support is another decisive gap. Obsidian ships polished native iOS and Android apps that work offline. TriliumNext has a Capacitor-based Android app that lacks background sync, and it still has no official native iOS app. On an iPhone or iPad, TriliumNext users rely on the mobile web UI, a PWA, or third-party clients.',
					'Interface polish matters too. Obsidian feels calm and modern out of the box, with hundreds of themes and more than 2,000 community plugins. The downside shows up once you move beyond notes: the desktop app and sync backend are closed source, Obsidian Sync is paid from day one with no official self-hosted server, and adding tasks, calendars, Kanban boards, or AI pushes you into installing and maintaining a stack of community plugins.',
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
				id: 'side-by-side-comparison',
				heading: 'Side-by-side: Obsidian vs. Trilium Notes (TriliumNext)',
				paragraphs: [
					'Both tools are built for single-user personal knowledge bases first, yet they make opposite bets on storage, licensing, sync, and mobile clients.',
				],
				table: {
					headers: ['Dimension', 'Obsidian', 'Trilium Notes (TriliumNext)'],
					rows: [
						[
							'License & governance',
							'Closed-source client and sync backend; free for personal and commercial use',
							'AGPL-3.0 open source; transferred from @zadam to TriliumNext/Trilium in June 2025',
						],
						[
							'Storage format',
							'Plain .md files in a local folder; easy to grep, script, and git-diff',
							'Single SQLite database (document.db); requires export for external file tools',
						],
						[
							'Note structure',
							'Folders, wikilinks, tags, backlinks, and graph view',
							'Infinite note tree with multi-parent cloning, hoisting, and attribute inheritance',
						],
						[
							'Editor',
							'Markdown live preview and source mode',
							'CKEditor 5 WYSIWYG, code notes, Mermaid, Excalidraw/canvas, and relation maps',
						],
						[
							'Sync & web access',
							'Paid Obsidian Sync ($4–$8/mo yearly) or DIY Syncthing/Git; no official web UI',
							'Free built-in Docker self-hosted sync server and full web UI; version-locked between client and server',
						],
						[
							'Tasks & calendar',
							'Community plugins (Tasks, Dataview, Full Calendar) using inline Markdown conventions',
							'Built-in #calendarRoot Day Notes; no native task manager (requires showcase templates, todoDate attributes, and JS scripts)',
						],
						[
							'Extensibility',
							'2,000+ community JavaScript plugins and themes inside Electron',
							'Promoted attributes, relations, ETAPI, and custom inline JavaScript scripts',
						],
						[
							'Mobile apps',
							'Official iOS and Android apps with full offline support',
							'Capacitor Android app with no background sync; no official native iOS app (web/PWA or third-party only)',
						],
						[
							'Collaboration',
							'Shared vaults on paid Obsidian Sync; asynchronous file sync',
							'Single-user focus; no real-time multi-user team editing',
						],
						[
							'Interface & feel',
							'Modern, customizable Electron desktop UI',
							'Utilitarian, denser CKEditor/Electron interface that feels dated beside newer apps',
						],
						[
							'AI & agents',
							'Community plugins or pointing external agents at the Markdown folder',
							'Community scripts or custom ETAPI integrations; no native agent runtime',
						],
					],
				},
			},
			{
				id: 'daily-friction-points',
				heading: 'The pain points users report after living in both apps',
				paragraphs: [
					'Long-term threads on Reddit, Hacker News, and GitHub point to recurring frustrations on both sides. Knowing them upfront saves weeks of migration work.',
					'Most users who eventually look for a third option hit the same walls:',
				],
				bullets: [
					'TriliumNext has no native task manager: managing to-dos means importing community showcase templates, adding promoted attributes such as todoDate, and wiring custom JavaScript scripts.',
					'TriliumNext refactors can break personal scripts: rapid modernization under TriliumNext has improved the codebase, yet older custom widgets and scripts sometimes stop working between releases.',
					'TriliumNext uses version-locked sync inside document.db: desktop clients refuse to sync until their version matches your server, plain-text tools and Git diffs cannot read SQLite directly, and iOS still has no official native app.',
					'Obsidian stays closed source with paid sync: there is no official self-hosted sync server or native web UI, so multi-device syncing means paying for Obsidian Sync or maintaining Syncthing or Git yourself.',
					'Obsidian creates plugin fatigue outside plain notes: getting tasks, calendars, project boards, and AI working smoothly often means installing and babysitting 8 to 12 community plugins with their own Markdown conventions.',
				],
			},
			{
				id: 'noura-best-of-both',
				heading:
					'When Noura fits better: plain Markdown files with open-source self-hosted sync',
				paragraphs: [
					'A lot of people compare Obsidian and Trilium Notes because they want plain Markdown files on disk and an open-source app with official self-hosted sync. Neither app gives you both at once. That exact gap is why we built Noura.',
					'Noura stores every note, task, project brief, calendar entry, meeting transcript, and AI conversation as plain Markdown and ordinary files in one folder on your computer. Noura keeps a local SQLite search index (index.sqlite) strictly as a disposable cache: delete it at any time and Noura rebuilds the exact same workspace from disk. You keep full Git, grep, VS Code, and external editor compatibility with zero SQLite lock-in.',
					'Both the desktop app and the official sync server are open source under the MIT license. The desktop client is written natively in Rust with egui for macOS, Windows, and Linux, giving you a calmer, cleaner interface and faster startup than Trilium’s utilitarian CKEditor shell or a heavy Electron plugin stack. Optional end-to-end encrypted sync runs either on our hosted plans (Free 100 MB tier for up to 4 members, Standard at $4/mo yearly or $5/mo monthly, Plus at $8/mo yearly or $10/mo monthly for up to 20 members) or on your own server with SQLite or PostgreSQL for zero license cost. To be upfront about where Noura stands today: native desktop builds ship now for macOS, Windows, and Linux, while mobile apps are still on the roadmap.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing a calm native Rust interface with plain Markdown folders and an open note',
					caption:
						'Noura combines a calm native Rust + egui interface with plain Markdown files in one folder on disk, treating SQLite strictly as a rebuildable cache.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'built-in-workflows',
				heading:
					'Built-in Tasks, Projects, Calendar, and local speech without plugin maintenance',
				paragraphs: [
					'TriliumNext makes you script your own task workflow with promoted attributes and custom JavaScript. Obsidian makes you assemble Tasks, Dataview, Kanban, and Full Calendar plugins and remember emoji syntax. Noura ships those daily workflows first-party out of the box, built as optional, replaceable WebAssembly plugins that run on the exact same capability boundary as third-party plugins.',
					'Turn on only the tools a folder needs in Settings > Plugins:',
				],
				bullets: [
					'Tasks with Today, Next 7 days, All, and My lists views, due dates, and priorities saved directly to readable workspace files.',
					'Projects with Board, List, and Files views so docs and Kanban cards stay in the same folder.',
					'Calendar with month, week, and day grids linked to your dated tasks and notes.',
					'Local on-device Dictation and Meeting Transcription capturing microphone and system audio directly to searchable Markdown without uploading recordings to a cloud service.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura Tasks plugin showing Today, Next 7 days, All, and My lists views inside the native desktop interface',
					caption:
						'Tasks ships built in with Today, Next 7 days, All, and My lists views backed by plain Markdown files, with no JavaScript hacks or multi-plugin stacks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'long-running-agents-orbs',
				heading: 'Built-in long-running agents (Orbs) on your own files',
				paragraphs: [
					'By late 2026, serious AI workflows have moved well past chat sidebars. People now run persistent, long-running agents on schedules and triggers: DIY local daemons like OpenClaw, or cloud VM agents such as Claude Duet, Grok Bot, Meta Muse, and Manus. Hosted VM agents come with real custody risk: Manus even had to wipe months of user data during its 2026 Meta acquisition unwind, reminding everyone what happens when an external platform holds your agent’s working memory.',
					'Noura builds long-running agents directly into your local workspace through Orbs. Each Orb is defined as plain Markdown instructions with persistent Markdown memory right inside your folder, so you can inspect, edit, or version-control how your agent behaves just like any other note. Orbs run on schedules or workspace triggers (such as summarizing a fresh local meeting transcript and proposing follow-up tasks), using your own API keys, ChatGPT Plus/Pro sign-in, or local Ollama models.',
					'Safety lives in the Rust kernel rather than a polite system prompt. Every Orb operates under signed, scoped Grants that pin its allowed folders, tools, and network hosts. Noura enforces Rule of Two taint tracking: once a run reads untrusted input from the web, a shared edit, a plugin, or a browser tool, the runtime pauses and asks for explicit approval before workspace text can leave the machine.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface running inside the local Markdown workspace with scoped permissions',
					caption:
						'Orbs store their instructions and persistent memory as plain Markdown inside your folder, guarded by signed Grants and Rule of Two taint checks.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Choose Obsidian if plain Markdown files, mature iOS and Android apps, and a 2,000+ plugin catalog matter most and you are fine with a closed-source client.',
			'Choose TriliumNext if you want an AGPL-3.0 tree with note cloning, hoisting, inline JS scripting, and a built-in Docker sync server with a web UI.',
			'Choose Noura if you want plain Markdown files on disk, a calmer MIT Rust desktop app, MIT self-hosted or hosted E2EE sync, built-in Tasks/Projects/Calendar/Speech, and integrated long-running Orbs.',
		],
		relatedLinks: [
			{ label: 'Noura vs. Obsidian', href: '/blog/noura-vs-obsidian/' },
			{ label: 'Noura vs. Trilium Notes', href: '/blog/noura-vs-trilium/' },
			{
				label: 'Why SQLite is a disposable cache in Noura',
				href: '/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Self-host encrypted Markdown sync',
				href: '/blog/self-host-end-to-end-encrypted-markdown-sync/',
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
					'Yes. In June 2025, original author @zadam transferred the zadam/trilium repository to TriliumNext/Trilium. TriliumNext is now the active official continuation under the AGPL-3.0 license.',
			},
			{
				question:
					'Which is better for plain Markdown files: Obsidian or TriliumNext?',
				answer:
					'Obsidian stores every note as a plain .md file in a local folder you can edit externally or track in Git. TriliumNext stores all notes and metadata inside a single SQLite file (document.db), so external tools need an export or ETAPI call.',
			},
			{
				question:
					'Does TriliumNext have an official iOS app or built-in task manager?',
				answer:
					'No on both counts. TriliumNext has a Capacitor Android app without background sync and no official native iOS app (iOS users rely on the web UI, PWA, or third-party clients). Task tracking requires showcase templates, promoted attributes like todoDate, and custom JavaScript.',
			},
			{
				question: 'Can you self-host sync for Obsidian and TriliumNext?',
				answer:
					'TriliumNext includes an official Docker self-hosted sync server and web UI for free, though client and server versions must match. Obsidian has no official self-hosted sync server; users either pay for Obsidian Sync or configure third-party tools like Syncthing, Git, or LiveSync.',
			},
			{
				question:
					'How does Noura compare if I want Obsidian’s files and Trilium’s open-source self-hosting?',
				answer:
					'Noura keeps every note, task, project, calendar item, transcript, and Orb memory file as plain Markdown on disk (with SQLite only as a disposable search cache) while shipping an MIT-licensed Rust desktop app and an official MIT end-to-end encrypted sync server you can self-host or use via hosted plans starting with a Free 100 MB tier.',
			},
		],
	},
	fr: {
		slug: 'obsidian-vs-trilium',
		title:
			'Obsidian vs Trilium Notes : fichiers Markdown contre arbre auto-hébergé',
		metaTitle: 'Obsidian vs Trilium Notes (TriliumNext) en 2026 | Noura',
		description:
			'Comparez Obsidian et Trilium Notes (TriliumNext) : stockage Markdown ou SQLite, synchro auto-hébergée, tâches, mobile et l’alternative Noura.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Obsidian et Trilium Notes séduisent les personnes qui veulent garder la main sur une grande base de connaissances personnelle. Les deux outils prennent des routes opposées : Obsidian range des fichiers Markdown ordinaires dans un dossier local avec un client à code fermé, tandis que TriliumNext (la suite officielle de Trilium Notes sous licence AGPL-3.0) stocke un arbre infini de notes clonables dans une unique base SQLite avec serveur de synchronisation et interface web intégrés.',
		heroVisual: {
			src: '/blog/obsidian-vs-trilium.webp',
			alt: 'Comparaison visuelle entre un coffre Markdown local Obsidian et un arbre de connaissances auto-hébergé Trilium Notes',
			caption:
				'Obsidian mise sur les fichiers Markdown simples et un vaste catalogue d’extensions ; TriliumNext mise sur une hiérarchie libre avec synchronisation auto-hébergée incluse.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'storage-and-architecture',
				heading: 'Dossier Markdown ordinaire contre base SQLite unique',
				paragraphs: [
					'Presque toutes les différences entre Obsidian et Trilium Notes découlent de la façon dont chaque logiciel écrit sur votre disque. Obsidian ouvre un simple dossier rempli de fichiers .md. Vous pouvez chercher dans votre coffre avec ripgrep, modifier vos métadonnées avec un script Python, ouvrir une note dans VS Code ou Vim et suivre chaque révision dans Git. Si vous quittez Obsidian demain, vos fichiers restent lisibles sans aucune exportation.',
					'Trilium Notes fait le choix inverse. En juin 2025, son créateur @zadam a transféré le dépôt zadam/trilium vers TriliumNext/Trilium, qui porte désormais le développement officiel sous licence AGPL-3.0. Dans TriliumNext, chaque note, révision, attribut, relation et pièce jointe vit dans un seul fichier SQLite appelé document.db.',
					'Centraliser les données dans SQLite autorise des fonctions difficiles à reproduire dans de simples dossiers, comme afficher exactement la même note sous trois branches sans la dupliquer ou exécuter des requêtes sur des attributs promus. Le revers apparaît dès qu’un autre outil doit toucher vos notes : impossible d’utiliser grep depuis un terminal, d’éditer un fichier dans un autre éditeur ou de lire un diff Git propre sans passer par une exportation.',
				],
				diagram: {
					src: '/blog/diagrams/obsidian-vs-trilium-storage-fr.webp',
					alt: 'Comparatif entre un coffre Obsidian en fichiers Markdown bruts et le dossier TriliumNext utilisant une base SQLite unique document.db',
					caption: 'Obsidian écrit des fichiers Markdown lisibles sur disque. TriliumNext regroupe toutes vos notes dans document.db avec des sauvegardes dans backup/.',
					width: 1840,
					height: 820,
				},
			},
			{
				id: 'why-people-pick-triliumnext',
				heading: 'Pourquoi certains utilisateurs choisissent TriliumNext',
				paragraphs: [
					'Les personnes qui quittent Obsidian pour TriliumNext mettent souvent en avant des fonctions difficiles à recréer proprement dans un coffre Markdown.',
					'La structure en arbre fait souvent la différence. TriliumNext propose une arborescence illimitée avec clonage et hissage (hoisting). Le clonage place une même note sous plusieurs parents en même temps ; la modifier à un endroit met à jour toutes les branches puisqu’il s’agit du même enregistrement. Le hissage isole temporairement une branche comme racine de la barre latérale afin de travailler sur un projet sans bruit visuel.',
					'L’auto-hébergement clé en main règle un autre problème fréquent. L’image Docker officielle de TriliumNext fournit gratuitement un serveur de synchronisation et une interface web complète. Vous accédez à votre base depuis le navigateur d’un poste de travail verrouillé, sans installer l’application ni configurer Syncthing ou Git.',
					'L’éditeur et le journal quotidien arrivent prêts dès le départ. TriliumNext embarque CKEditor 5 pour une mise en forme WYSIWYG riche (tableaux, formules, canevas) ainsi qu’une racine #calendarRoot qui crée automatiquement vos notes journalières classées par année, mois et jour.',
					'Pour les profils techniques, TriliumNext sert aussi de plateforme scriptable sous licence libre. Entre les attributs promus, les relations typées, l’API REST ETAPI et les notes de code JavaScript exécutées dans l’application, on peut bâtir un wiki personnel ou un tableau de suivi sans abonnement ni binaire fermé.',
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
				id: 'why-people-pick-obsidian',
				heading: 'Là où Obsidian garde une longueur d’avance',
				paragraphs: [
					'Obsidian reste plus convaincant si la pérennité de vos fichiers, l’usage mobile et le confort de lecture passent avant l’auto-hébergement intégré.',
					'Un dossier de fichiers Markdown vieillit bien. Sans couche SQLite obligatoire, vous branchez directement vos scripts, générateurs de sites ou agents de code sur le dossier sans écrire de client ETAPI. Les rétroliens, le sélecteur rapide et le graphe restent réactifs même avec plusieurs milliers de notes.',
					'Le mobile crée un écart encore plus net. Obsidian propose des applications iOS et Android abouties qui tournent hors ligne. Côté TriliumNext, l’application Android (basée sur Capacitor) ne gère pas la synchronisation en arrière-plan, et aucune application iOS native officielle n’existe : sur iPhone ou iPad, il faut passer par la version web, une PWA ou une application tierce.',
					'La finition joue aussi. Obsidian présente une interface soignée dès l’ouverture, avec des centaines de thèmes et plus de 2 000 extensions communautaires. Les limites arrivent quand on sort de la prise de notes : le client et le serveur de synchronisation sont à code fermé, Obsidian Sync est payant dès le premier jour sans serveur auto-hébergeable officiel, et ajouter des tâches, un calendrier, un tableau Kanban ou de l’IA oblige à empiler puis entretenir une dizaine de modules communautaires.',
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
				id: 'side-by-side-comparison',
				heading: 'Comparatif côte à côte : Obsidian vs Trilium Notes (TriliumNext)',
				paragraphs: [
					'Les deux applications visent d’abord un usage individuel, mais elles divergent sur le stockage, la licence, la synchronisation et le mobile.',
				],
				table: {
					headers: ['Critère', 'Obsidian', 'Trilium Notes (TriliumNext)'],
					rows: [
						[
							'Licence et gouvernance',
							'Client et serveur de synchro à code fermé ; gratuit en usage personnel et commercial',
							'Libre sous licence AGPL-3.0 ; transféré de @zadam vers TriliumNext/Trilium en juin 2025',
						],
						[
							'Format de stockage',
							'Fichiers .md simples dans un dossier local ; compatibles grep, scripts et Git',
							'Base SQLite unique (document.db) ; export nécessaire pour les outils externes',
						],
						[
							'Organisation des notes',
							'Dossiers, liens wiki, étiquettes, rétroliens et vue graphe',
							'Arbre infini avec clonage multi-parents, hissage de branches et héritage d’attributs',
						],
						[
							'Éditeur',
							'Markdown en aperçu direct et mode source',
							'CKEditor 5 WYSIWYG, notes de code, Mermaid, canevas et cartes relationnelles',
						],
						[
							'Synchro et accès web',
							'Obsidian Sync payant (4 à 8 $/mois annuel) ou Syncthing/Git ; aucune interface web officielle',
							'Serveur Docker auto-hébergé gratuit et interface web intégrée ; versions client et serveur couplées',
						],
						[
							'Tâches et calendrier',
							'Modules communautaires (Tasks, Dataview, Full Calendar) via syntaxe Markdown dédiée',
							'Notes journalières #calendarRoot intégrées ; aucun gestionnaire de tâches natif (modèles, todoDate et scripts JS requis)',
						],
						[
							'Extensibilité',
							'Plus de 2 000 extensions JavaScript et thèmes dans Electron',
							'Attributs promus, relations, API ETAPI et scripts JavaScript internes',
						],
						[
							'Applications mobiles',
							'Applications officielles iOS et Android complètes hors ligne',
							'App Android Capacitor sans synchro en arrière-plan ; aucune app iOS native officielle (web/PWA ou tiers)',
						],
						[
							'Collaboration',
							'Partage de coffre sur Obsidian Sync payant ; synchro asynchrone',
							'Conçu pour un seul utilisateur ; pas d’édition multi-utilisateurs en temps réel',
						],
						[
							'Interface et sensation',
							'Interface Electron moderne et personnalisable',
							'Interface CKEditor/Electron utilitaire et plus dense, à l’allure plus datée',
						],
						[
							'IA et agents',
							'Modules tiers ou agents externes pointés sur le dossier Markdown',
							'Scripts communautaires ou connecteurs ETAPI ; aucun moteur d’agents natif',
						],
					],
				},
			},
			{
				id: 'daily-friction-points',
				heading: 'Les irritants fréquents après plusieurs mois d’utilisation',
				paragraphs: [
					'Les retours d’utilisateurs sur Reddit, Hacker News et GitHub font remonter les mêmes frictions des deux côtés. Les connaître à l’avance évite une migration regrettée.',
					'Les personnes qui finissent par chercher une troisième voie butent presque toujours sur les mêmes limites :',
				],
				bullets: [
					'Aucun gestionnaire de tâches natif dans TriliumNext : suivre ses tâches demande d’importer des modèles communautaires, de déclarer des attributs promus comme todoDate et de maintenir des scripts JavaScript.',
					'Des scripts personnels fragiles dans TriliumNext : les refontes rapides du projet modernisent la base de code, mais cassent parfois d’anciens scripts ou widgets maison entre deux versions.',
					'Synchronisation verrouillée par version et enfermement SQLite dans TriliumNext : le client de bureau refuse de synchroniser tant que sa version ne correspond pas à celle du serveur, document.db coupe l’accès aux outils texte brut et à Git, et iOS n’a toujours pas d’application native officielle.',
					'Code fermé et synchro payante dans Obsidian : sans serveur officiel auto-hébergeable ni interface web native, synchroniser plusieurs appareils oblige à payer Obsidian Sync ou à maintenir Syncthing ou Git.',
					'Fatigue d’extensions dans Obsidian : dès qu’on ajoute tâches, calendrier, tableaux de projet et IA, il faut installer puis entretenir 8 à 12 modules communautaires aux syntaxes propres.',
				],
			},
			{
				id: 'noura-best-of-both',
				heading:
					'Quand Noura convient mieux : fichiers Markdown et synchro libre auto-hébergeable',
				paragraphs: [
					'Beaucoup de personnes comparent Obsidian et Trilium Notes parce qu’elles veulent à la fois des fichiers Markdown ordinaires sur disque et un outil libre avec serveur de synchronisation auto-hébergeable officiel. Aucun des deux ne réunit ces deux exigences. Noura a été conçu précisément pour combler ce vide.',
					'Noura enregistre chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et conversation IA sous forme de fichiers Markdown et ordinaires dans un seul dossier sur votre ordinateur. La base locale SQLite (index.sqlite) sert uniquement de cache de recherche jetable : supprimez-la quand vous voulez et Noura reconstruit l’état exact de votre espace depuis vos fichiers. Vous gardez Git, grep, VS Code et tous vos outils texte brut sans enfermement SQLite.',
					'L’application de bureau et le serveur de synchronisation officiel sont tous deux libres sous licence MIT. Le client est écrit nativement en Rust avec egui pour macOS, Windows et Linux, ce qui donne une interface nettement plus calme, lisible et vive que l’enveloppe CKEditor/Electron de Trilium ou un Obsidian chargé d’extensions. La synchronisation chiffrée de bout en bout reste optionnelle : hébergée (forfait Gratuit 100 Mo jusqu’à 4 membres, Standard à 4 $/mois annuel ou 5 $/mois mensuel, Plus à 8 $/mois annuel ou 10 $/mois mensuel jusqu’à 20 membres) ou auto-hébergée sur votre serveur avec SQLite ou PostgreSQL pour 0 $ de licence. Soyons transparents sur un point : les versions de bureau natives tournent déjà sur macOS, Windows et Linux, tandis que les applications mobiles sont encore sur la feuille de route.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Interface de bureau native de Noura affichant des dossiers Markdown et une note ouverte',
					caption:
						'Noura réunit une interface native calme en Rust et egui avec des fichiers Markdown ordinaires sur disque, SQLite servant uniquement de cache reconstructible.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'built-in-workflows',
				heading:
					'Tâches, Projets, Calendrier et voix locale intégrés sans empiler d’extensions',
				paragraphs: [
					'TriliumNext vous oblige à bricoler vos tâches à coups d’attributs promus et de JavaScript. Obsidian vous pousse à assembler Tasks, Dataview, Kanban et Full Calendar en mémorisant une syntaxe à émojis. Noura livre ces outils dès l’installation comme extensions WebAssembly officielles, activables par dossier et remplaçables sur la même frontière de permissions que les modules tiers.',
					'Dans Réglages > Extensions, vous activez uniquement ce dont un dossier a besoin :',
				],
				bullets: [
					'Tâches avec les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes, échéances et priorités enregistrées directement en Markdown lisible.',
					'Projets avec les vues Tableau, Liste et Fichiers pour garder documentation et tableau Kanban dans le même dossier.',
					'Calendrier en grille mensuelle, hebdomadaire ou quotidienne reliée à vos tâches datées et à vos notes.',
					'Dictée vocale et Transcription de réunions en local (micro et audio système) écrivant des transcriptions Markdown consultables sur votre machine, sans téléversement dans un nuage tiers.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Extension Tâches de Noura affichant les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes dans l’interface native',
					caption:
						'Tâches arrive prête à l’emploi avec ses vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes appuyées sur du Markdown ordinaire, sans scripts JavaScript ni chaîne d’extensions.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'long-running-agents-orbs',
				heading: 'Des agents durables intégrés (Orbs) directement sur vos fichiers',
				paragraphs: [
					'Fin 2026, les usages sérieux de l’IA ont dépassé le simple panneau de chat latéral. Les utilisateurs font tourner des agents persistants sur horaire ou sur déclencheur : des démons locaux bricolés comme OpenClaw, ou des agents sur machines virtuelles infonuagiques comme Claude Duet, Grok Bot, Meta Muse et Manus. Confier sa mémoire de travail à une plateforme d’agents hébergée comporte un vrai risque de garde : Manus a dû effacer des mois de données utilisateurs lors de la réorganisation liée à son rachat par Meta en 2026.',
					'Noura intègre ces agents durables dans votre espace local grâce aux Orbs. Chaque Orb vit sous forme de consignes en Markdown accompagnées d’une mémoire Markdown persistante dans votre dossier, que vous pouvez relire, corriger ou suivre dans Git comme n’importe quelle note. Un Orb tourne sur calendrier ou sur déclencheur (par exemple résumer une transcription locale de réunion et proposer les tâches de suivi) avec vos propres clés API, une connexion ChatGPT Plus/Pro ou des modèles Ollama en local.',
					'La sécurité repose sur le noyau Rust plutôt que sur une consigne système. Chaque Orb fonctionne avec des Grants signés qui bornent ses dossiers, ses outils et ses hôtes réseau. Noura applique la règle des deux (Rule of Two) : dès qu’une exécution lit une source externe non fiable (web, modification d’un autre membre, extension ou navigateur), le moteur met l’appel en pause et demande votre accord explicite avant de laisser sortir du texte de votre espace.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface de chat IA et d’Orbs de Noura travaillant dans un dossier Markdown local sous permissions contrôlées',
					caption:
						'Les Orbs rangent leurs consignes et leur mémoire persistante en Markdown dans votre dossier, encadrés par des Grants signés et la règle des deux.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Choisissez Obsidian si les fichiers Markdown simples, des applications iOS et Android mûres et plus de 2 000 extensions priment sur le code source libre.',
			'Choisissez TriliumNext si vous voulez un arbre AGPL-3.0 avec clonage de notes, hissage, scripts JS internes et serveur Docker avec interface web inclus.',
			'Choisissez Noura si vous voulez des fichiers Markdown sur disque, une application de bureau Rust sous licence MIT plus calme, la synchro chiffrée auto-hébergeable ou hébergée, Tâches/Projets/Calendrier/Voix intégrés et des Orbs durables.',
		],
		relatedLinks: [
			{ label: 'Noura vs Obsidian', href: '/fr/blog/noura-vs-obsidian/' },
			{ label: 'Noura vs Trilium Notes', href: '/fr/blog/noura-vs-trilium/' },
			{
				label: 'Pourquoi SQLite est un cache jetable dans Noura',
				href: '/fr/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Auto-héberger la synchro Markdown chiffrée',
				href: '/fr/blog/self-host-end-to-end-encrypted-markdown-sync/',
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
					'Oui. En juin 2025, l’auteur d’origine @zadam a transféré le dépôt zadam/trilium vers TriliumNext/Trilium, qui assure désormais la suite officielle sous licence AGPL-3.0.',
			},
			{
				question:
					'Lequel gère le mieux les fichiers Markdown simples : Obsidian ou TriliumNext ?',
				answer:
					'Obsidian enregistre chaque note comme un fichier .md ordinaire dans un dossier local, directement lisible par d’autres éditeurs ou par Git. TriliumNext range toutes les notes et métadonnées dans une base SQLite unique (document.db), ce qui demande un export ou l’API ETAPI pour les outils externes.',
			},
			{
				question:
					'TriliumNext dispose-t-il d’une application iOS officielle ou de tâches natives ?',
				answer:
					'Non pour les deux. TriliumNext propose une application Android Capacitor sans synchronisation en arrière-plan et aucune application iOS native officielle (accès par navigateur, PWA ou clients tiers). Les tâches demandent des modèles communautaires, des attributs promus comme todoDate et des scripts JavaScript.',
			},
			{
				question:
					'Peut-on auto-héberger la synchronisation d’Obsidian et de TriliumNext ?',
				answer:
					'TriliumNext fournit gratuitement un serveur de synchronisation Docker officiel et une interface web, à condition de garder client et serveur sur la même version. Obsidian n’offre aucun serveur officiel libre : il faut payer Obsidian Sync ou configurer Syncthing, Git ou LiveSync.',
			},
			{
				question:
					'Où se place Noura si je veux les fichiers d’Obsidian et l’auto-hébergement libre de Trilium ?',
				answer:
					'Noura garde toutes vos notes, tâches, fiches de projet, entrées de calendrier, transcriptions et mémoires d’Orbs en Markdown ordinaire sur disque (avec SQLite uniquement en cache jetable), tout en offrant un client Rust MIT et un serveur officiel MIT de synchronisation chiffrée de bout en bout, auto-hébergeable gratuitement ou hébergé dès le forfait Gratuit 100 Mo.',
			},
		],
	},
	es: {
		slug: 'obsidian-vs-trilium',
		title:
			'Obsidian vs. Trilium Notes: archivos Markdown frente a un árbol autoalojado',
		metaTitle: 'Obsidian vs. Trilium Notes (TriliumNext) en 2026 | Noura',
		description:
			'Compara Obsidian y Trilium Notes (TriliumNext) en formato de almacenamiento, clonación, sincronización autoalojada, tareas, apps móviles y cuándo encaja mejor Noura.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Obsidian y Trilium Notes atraen a quienes buscan control a largo plazo sobre una base de conocimiento personal grande. Resuelven el problema de maneras opuestas: Obsidian guarda archivos Markdown simples en una carpeta local detrás de un cliente de código cerrado, mientras que TriliumNext (la continuación oficial activa de Trilium Notes bajo licencia AGPL-3.0) guarda un árbol infinito de notas clonables dentro de una sola base de datos SQLite con servidor de sincronización autoalojado e interfaz web integrados.',
		heroVisual: {
			src: '/blog/obsidian-vs-trilium.webp',
			alt: 'Comparación visual de bóvedas Markdown locales de Obsidian y árboles de conocimiento autoalojados de Trilium Notes',
			caption:
				'Obsidian prioriza archivos Markdown simples y un enorme catálogo de plugins; TriliumNext prioriza una jerarquía de código abierto con sincronización autoalojada incluida.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'storage-and-architecture',
				heading: 'Carpetas Markdown simples frente a una sola base SQLite',
				paragraphs: [
					'Todas las demás diferencias entre Obsidian y Trilium Notes nacen de cómo escribe cada aplicación en el disco. Obsidian abre una carpeta común de archivos .md. Puedes buscar en la bóveda con ripgrep, editar frontmatter en lote con Python, abrir un archivo en VS Code o Vim, o llevar el historial en Git. Si dejas de usar Obsidian mañana, tus notas siguen siendo legibles sin exportar nada.',
					'Trilium Notes sigue el camino de la base de datos. En junio de 2025, su creador original @zadam transfirió el repositorio zadam/trilium a TriliumNext/Trilium, que hoy es la continuación oficial activa bajo licencia AGPL-3.0. Cada nota, revisión, atributo, relación y archivo adjunto en TriliumNext vive dentro de un único archivo SQLite llamado document.db.',
					'Meter todo en SQLite permite a TriliumNext ofrecer funciones difíciles de replicar en carpetas simples, como ubicar exactamente la misma nota en tres ramas del árbol sin duplicarla o correr consultas personalizadas sobre atributos promovidos. La contrapartida aparece en cuanto quieres usar herramientas externas: no puedes hacer grep directo desde la terminal, editar notas en otro editor de texto ni revisar diffs limpios en Git sin exportar primero.',
				],
				diagram: {
					src: '/blog/diagrams/obsidian-vs-trilium-storage-es.webp',
					alt: 'Comparación entre una bóveda de Obsidian con archivos Markdown simples frente a TriliumNext guardando todas las notas en una sola base SQLite document.db',
					caption:
						'Obsidian escribe archivos Markdown legibles en disco. TriliumNext guarda cada nota dentro de document.db y conserva instantáneas programadas en backup/.',
					width: 1840,
					height: 820,
				},
			},
			{
				id: 'why-people-pick-triliumnext',
				heading: 'Por qué mucha gente elige TriliumNext en lugar de Obsidian',
				paragraphs: [
					'Quienes pasan de Obsidian a TriliumNext suelen señalar capacidades concretas que resultan incómodas de imitar en una bóveda Markdown.',
					'El árbol de notas suele ser el principal atractivo. TriliumNext admite una jerarquía infinita con clonación de notas y enfoque de subárbol (hoisting). La clonación coloca una misma nota bajo varias ramas padre a la vez; editarla en una rama actualiza todos los sitios porque es el mismo registro. El hoisting aísla cualquier subárbol para convertirlo de forma temporal en la raíz de la barra lateral, transformando un proyecto en un espacio tranquilo.',
					'La sincronización autoalojada integrada resuelve otro problema frecuente. Correr la imagen oficial de Docker de TriliumNext te da un servidor de sincronización gratuito y una interfaz web completa desde el primer minuto. Puedes abrir tus notas en el navegador de una laptop corporativa restringida sin instalar software de escritorio ni mantener Syncthing o Git.',
					'La edición enriquecida y el diario también vienen listos. TriliumNext integra CKEditor 5 para formato WYSIWYG, tablas, fórmulas matemáticas y lienzos, junto a una estructura #calendarRoot de notas diarias que crea entradas por año, mes y día automáticamente.',
					'Para usuarios técnicos, TriliumNext también funciona como plataforma personal programable bajo licencia abierta. Los atributos promovidos, las relaciones tipadas, la interfaz REST ETAPI y las notas de código JavaScript integradas permiten crear paneles y seguidores propios sin pagar sincronización ni depender de binarios cerrados.',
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
				id: 'why-people-pick-obsidian',
				heading: 'Dónde Obsidian lleva ventaja',
				paragraphs: [
					'Obsidian sigue por delante para cualquiera que valore la longevidad de los archivos, el acceso móvil y un entorno de escritura limpio por encima del autoalojamiento integrado.',
					'Las bóvedas en Markdown simple envejecen bien. Como los archivos viven en el sistema de archivos sin envoltorio de base de datos, puedes apuntar agentes de código, scripts de shell, generadores de sitios estáticos u otro editor a la misma carpeta sin escribir un cliente ETAPI. Los enlaces inversos, el cambio rápido y la vista de grafo se mantienen ágiles incluso con miles de notas.',
					'El soporte móvil abre otra brecha clara. Obsidian ofrece aplicaciones nativas pulidas para iOS y Android que funcionan sin conexión. TriliumNext tiene una app de Android basada en Capacitor sin sincronización en segundo plano y todavía no cuenta con una app nativa oficial para iOS. En iPhone o iPad, los usuarios de TriliumNext dependen de la web móvil, una PWA o clientes de terceros.',
					'El cuidado visual también pesa. Obsidian se siente sereno y actual desde el inicio, con cientos de temas y más de 2,000 plugins de la comunidad. La parte menos cómoda aparece al salir de las notas puras: el cliente y el backend de sincronización son de código cerrado, Obsidian Sync es de pago desde el primer día sin servidor autoalojado oficial, y añadir tareas, calendarios, tableros Kanban o IA te obliga a instalar y mantener una pila de plugins comunitarios.',
				],
				figure: {
					src: '/blog/apps/obsidian.webp',
					alt: 'Interfaz de escritorio de Obsidian en modo oscuro con árbol de archivos, nota Markdown, vista de grafo y menciones vinculadas',
					caption:
						'Obsidian en modo oscuro con barra lateral de archivos y etiquetas, una nota Markdown junto a la vista de grafo y paneles de esquema y enlaces inversos a la derecha.',
					width: 1920,
					height: 1018,
				},
			},
			{
				id: 'side-by-side-comparison',
				heading: 'Cara a cara: Obsidian vs. Trilium Notes (TriliumNext)',
				paragraphs: [
					'Ambas herramientas nacen para bases de conocimiento personales de un solo usuario, pero hacen apuestas opuestas en almacenamiento, licencia, sincronización y clientes móviles.',
				],
				table: {
					headers: ['Dimensión', 'Obsidian', 'Trilium Notes (TriliumNext)'],
					rows: [
						[
							'Licencia y gobernanza',
							'Cliente y backend de sincronización de código cerrado; gratuito para uso personal y comercial',
							'Código abierto AGPL-3.0; transferido de @zadam a TriliumNext/Trilium en junio de 2025',
						],
						[
							'Formato de almacenamiento',
							'Archivos .md simples en una carpeta local; fácil usar grep, scripts y git-diff',
							'Una sola base de datos SQLite (document.db); requiere exportar para herramientas externas',
						],
						[
							'Estructura de notas',
							'Carpetas, wikilinks, etiquetas, enlaces inversos y vista de grafo',
							'Árbol infinito con clonación en varios padres, hoisting y herencia de atributos',
						],
						[
							'Editor',
							'Vista previa en vivo de Markdown y modo fuente',
							'CKEditor 5 WYSIWYG, notas de código, Mermaid, Excalidraw/lienzo y mapas de relaciones',
						],
						[
							'Sincronización y acceso web',
							'Obsidian Sync de pago ($4–$8/mes anual) o Syncthing/Git por tu cuenta; sin interfaz web oficial',
							'Servidor Docker autoalojado gratis e interfaz web completa; versiones acopladas entre cliente y servidor',
						],
						[
							'Tareas y calendario',
							'Plugins comunitarios (Tasks, Dataview, Full Calendar) usando convenciones dentro de Markdown',
							'Notas diarias #calendarRoot integradas; sin gestor de tareas nativo (requiere plantillas, todoDate y scripts JS)',
						],
						[
							'Extensibilidad',
							'Más de 2,000 plugins JavaScript comunitarios y temas sobre Electron',
							'Atributos promovidos, relaciones, ETAPI y scripts JavaScript integrados',
						],
						[
							'Aplicaciones móviles',
							'Apps oficiales de iOS y Android con soporte completo sin conexión',
							'App Android Capacitor sin sincronización en segundo plano; sin app iOS nativa oficial (solo web/PWA o terceros)',
						],
						[
							'Colaboración',
							'Bóvedas compartidas con Obsidian Sync de pago; sincronización asíncrona de archivos',
							'Enfoque individual; sin edición multiusuario en tiempo real',
						],
						[
							'Interfaz y sensación',
							'Interfaz de escritorio Electron moderna y personalizable',
							'Interfaz CKEditor/Electron utilitaria y densa que se siente anticuada frente a apps recientes',
						],
						[
							'IA y agentes',
							'Plugins comunitarios o apuntar agentes externos a la carpeta Markdown',
							'Scripts comunitarios o integraciones ETAPI a medida; sin entorno nativo de agentes',
						],
					],
				},
			},
			{
				id: 'daily-friction-points',
				heading: 'Los roces que reportan los usuarios tras convivir con ambas apps',
				paragraphs: [
					'Las conversaciones en Reddit, Hacker News y GitHub repiten las mismas frustraciones en ambos bandos. Conocerlas antes ahorra semanas de migración.',
					'La mayoría de quienes acaban buscando una tercera opción tropiezan con los mismos muros:',
				],
				bullets: [
					'TriliumNext no tiene gestor de tareas nativo: llevar pendientes implica importar plantillas comunitarias, definir atributos promovidos como todoDate y cablear scripts JavaScript propios.',
					'Las refactorizaciones de TriliumNext pueden romper scripts personales: la modernización rápida bajo TriliumNext mejoró el código, pero widgets y scripts viejos a veces dejan de funcionar entre versiones.',
					'TriliumNext exige versiones iguales para sincronizar y encierra los datos en document.db: los clientes de escritorio no sincronizan hasta coincidir con la versión del servidor, las herramientas de texto plano y los diffs de Git no leen SQLite directo, y iOS sigue sin app nativa oficial.',
					'Obsidian sigue siendo cerrado y con sincronización de pago: no existe servidor autoalojado oficial ni interfaz web nativa, así que sincronizar varios dispositivos implica pagar Obsidian Sync o mantener Syncthing o Git por tu cuenta.',
					'Obsidian genera fatiga de plugins fuera de las notas puras: lograr que tareas, calendario, tableros de proyecto e IA funcionen juntos suele significar instalar y vigilar entre 8 y 12 plugins comunitarios con sus propias convenciones Markdown.',
				],
			},
			{
				id: 'noura-best-of-both',
				heading:
					'Cuándo encaja mejor Noura: archivos Markdown simples con sincronización libre autoalojada',
				paragraphs: [
					'Mucha gente compara Obsidian y Trilium Notes porque quiere archivos Markdown simples en disco y una aplicación de código abierto con servidor de sincronización autoalojado oficial. Ninguna de las dos ofrece ambas cosas a la vez. Ese espacio vacío es la razón por la que construimos Noura.',
					'Noura guarda cada nota, tarea, ficha de proyecto, entrada de calendario, transcripción de reunión y conversación de IA como archivos Markdown y comunes dentro de una sola carpeta en tu computadora. Mantiene un índice de búsqueda SQLite local (index.sqlite) estrictamente como caché desechable: bórralo cuando quieras y Noura reconstruye el mismo estado desde disco. Conservas compatibilidad total con Git, grep, VS Code y editores externos sin quedar atrapado en SQLite.',
					'Tanto la aplicación de escritorio como el servidor oficial de sincronización son código abierto bajo licencia MIT. El cliente está escrito de forma nativa en Rust con egui para macOS, Windows y Linux, lo que ofrece una interfaz más serena y un arranque más rápido que la carcasa utilitaria CKEditor de Trilium o un Electron cargado de plugins. La sincronización cifrada de extremo a extremo es opcional y corre en nuestros planes alojados (Gratuito de 100 MB hasta 4 miembros, Standard a $4/mes anual o $5/mes mensual, Plus a $8/mes anual o $10/mes mensual hasta 20 miembros) o en tu propio servidor con SQLite o PostgreSQL por $0 en licencias. Con total franqueza sobre el estado actual: las versiones nativas de escritorio ya están disponibles para macOS, Windows y Linux, mientras que las aplicaciones móviles siguen en la hoja de ruta.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando una interfaz nativa en Rust tranquila con carpetas Markdown simples y una nota abierta',
					caption:
						'Noura combina una interfaz nativa tranquila en Rust y egui con archivos Markdown simples en una carpeta en disco, tratando a SQLite estrictamente como una caché reconstruible.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'built-in-workflows',
				heading:
					'Tareas, Proyectos, Calendario y voz local integrados sin mantener cadenas de plugins',
				paragraphs: [
					'TriliumNext te obliga a programar tu flujo de tareas con atributos promovidos y JavaScript. Obsidian te empuja a ensamblar Tasks, Dataview, Kanban y Full Calendar y recordar sintaxis de emojis. Noura incluye estos flujos diarios de forma oficial desde el inicio, construidos como plugins WebAssembly opcionales y reemplazables sobre la misma frontera de capacidades que cualquier plugin de terceros.',
					'Activa solo las herramientas que necesita cada carpeta en Ajustes > Complementos:',
				],
				bullets: [
					'Tareas con vistas Hoy, Próximos 7 días, Todas y Mis listas, fechas límite y prioridades guardadas directamente en archivos legibles del espacio.',
					'Proyectos con vistas Tablero, Lista y Archivos para que documentación y tarjetas Kanban convivan en la misma carpeta.',
					'Calendario con cuadrículas mensual, semanal y diaria vinculadas a tus tareas con fecha y tus notas.',
					'Dictado local y Transcripción de reuniones en el dispositivo capturando micrófono y audio del sistema directo a Markdown buscable sin subir grabaciones a ningún servicio en la nube.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Plugin Tareas de Noura mostrando las vistas Hoy, Próximos 7 días, Todas y Mis listas dentro de la interfaz nativa de escritorio',
					caption:
						'Tareas viene integrado con vistas Hoy, Próximos 7 días, Todas y Mis listas respaldadas por archivos Markdown simples, sin parches en JavaScript ni pilas de plugins.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'long-running-agents-orbs',
				heading: 'Agentes persistentes integrados (Orbs) sobre tus propios archivos',
				paragraphs: [
					'Para finales de 2026, el trabajo serio con IA ya superó las barras laterales de chat. La gente ejecuta agentes persistentes por horario y disparadores: demonios locales caseros como OpenClaw o agentes en máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus. Los agentes en máquinas virtuales alojadas conllevan un riesgo real de custodia: Manus incluso tuvo que borrar meses de datos de usuarios durante el cierre de su adquisición por Meta en 2026, dejando claro qué ocurre cuando una plataforma externa guarda la memoria de trabajo de tu agente.',
					'Noura integra agentes persistentes directamente en tu espacio local mediante Orbs. Cada Orb se define como instrucciones en Markdown simple con memoria persistente en Markdown dentro de tu carpeta, de modo que puedes leer, editar o versionar su comportamiento como cualquier otra nota. Los Orbs corren por horario o disparadores del espacio (como resumir una transcripción local recién terminada y proponer tareas de seguimiento), usando tus propias claves de API, inicio de sesión de ChatGPT Plus/Pro o modelos locales de Ollama.',
					'La seguridad vive en el núcleo en Rust y no en un prompt cortés del sistema. Cada Orb opera bajo permisos firmados (Grants) acotados que fijan sus carpetas, herramientas y hosts de red permitidos. Noura aplica el seguimiento de contaminación de la Regla de dos: cuando una ejecución lee entrada no confiable de la web, una edición compartida, un plugin o el navegador, el entorno se pausa y pide aprobación explícita antes de dejar salir texto del espacio de trabajo.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat de IA y Orbs de Noura ejecutándose dentro del espacio Markdown local con permisos acotados',
					caption:
						'Los Orbs guardan sus instrucciones y su memoria persistente en Markdown simple dentro de tu carpeta, protegidos por permisos firmados y controles de la Regla de dos.',
					width: 2400,
					height: 1560,
				},
			},
		],
		takeaways: [
			'Elige Obsidian si los archivos Markdown simples, las apps maduras de iOS y Android y un catálogo de más de 2,000 plugins pesan más que tener un cliente de código cerrado.',
			'Elige TriliumNext si buscas un árbol AGPL-3.0 con clonación de notas, hoisting, scripts JS integrados y un servidor Docker con interfaz web incluido.',
			'Elige Noura si quieres archivos Markdown simples en disco, una app de escritorio nativa en Rust bajo licencia MIT más tranquila, sincronización E2EE MIT autoalojada o alojada, Tareas/Proyectos/Calendario/Voz integrados y Orbs persistentes.',
		],
		relatedLinks: [
			{ label: 'Noura vs. Obsidian', href: '/es/blog/noura-vs-obsidian/' },
			{ label: 'Noura vs. Trilium Notes', href: '/es/blog/noura-vs-trilium/' },
			{
				label: 'Por qué SQLite es una caché desechable en Noura',
				href: '/es/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Autoalojar sincronización Markdown cifrada',
				href: '/es/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Aislar agentes de IA con la Regla de dos',
				href: '/es/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: '¿Trilium Notes sigue mantenido en 2026?',
				answer:
					'Sí. En junio de 2025, su autor original @zadam transfirió el repositorio zadam/trilium a TriliumNext/Trilium. TriliumNext es hoy la continuación oficial activa bajo licencia AGPL-3.0.',
			},
			{
				question:
					'¿Cuál es mejor para archivos Markdown simples: Obsidian o TriliumNext?',
				answer:
					'Obsidian guarda cada nota como un archivo .md simple en una carpeta local que puedes editar desde fuera o seguir con Git. TriliumNext guarda todas las notas y metadatos dentro de un solo archivo SQLite (document.db), por lo que las herramientas externas necesitan exportar o llamar a ETAPI.',
			},
			{
				question:
					'¿TriliumNext tiene una app oficial para iOS o un gestor de tareas integrado?',
				answer:
					'No en ambos casos. TriliumNext tiene una app de Android con Capacitor sin sincronización en segundo plano y ninguna app nativa oficial para iOS (en iOS se usa la web, una PWA o clientes de terceros). Llevar tareas exige plantillas comunitarias, atributos promovidos como todoDate y JavaScript propio.',
			},
			{
				question:
					'¿Se puede autoalojar la sincronización de Obsidian y TriliumNext?',
				answer:
					'TriliumNext incluye un servidor oficial de sincronización en Docker y una interfaz web gratis, aunque las versiones de cliente y servidor deben coincidir. Obsidian no tiene servidor autoalojado oficial; los usuarios pagan Obsidian Sync o configuran herramientas de terceros como Syncthing, Git o LiveSync.',
			},
			{
				question:
					'¿Cómo encaja Noura si quiero los archivos de Obsidian y el autoalojamiento abierto de Trilium?',
				answer:
					'Noura guarda cada nota, tarea, proyecto, evento de calendario, transcripción y memoria de Orb como Markdown simple en disco (con SQLite solo como caché de búsqueda desechable) junto a una app de escritorio en Rust bajo licencia MIT y un servidor oficial MIT cifrado de extremo a extremo que puedes autoalojar o usar en planes alojados desde el plan Gratuito de 100 MB.',
			},
		],
	},
};
