import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-capacities',
		title:
			'Noura vs. Capacities: Plain Markdown, E2EE, and Free Tasks Beyond Closed Cloud PKM',
		metaTitle: 'Noura vs. Capacities: Plain Markdown, E2EE & Orbs | Noura',
		description:
			'Compare Noura and Capacities on plain Markdown files, E2EE vs. cloud plaintext, MIT licensing, paywalled Tasks/Calendar/MCP, 2026 pricing, and Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Capacities is one of the friendliest object-based note apps around, combining daily notes, typed objects, graph views, and Pro MCP chat connectors with clean Markdown export. Noura takes a local-first, MIT open-source path: ordinary Markdown files on disk, end-to-end encrypted sync, native Rust speed, free Tasks, Calendar, and offline transcription, and BYOK or Ollama Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-capacities.webp',
			alt: 'Noura vs. Capacities comparison graphic showing the Noura and Capacities app icons side by side',
			caption:
				'Capacities organizes cloud-synced spaces around typed objects and daily notes. Noura keeps notes, tasks, projects, calendar records, transcripts, and agent memory as plain Markdown files in one local folder.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'capacities-strengths-and-limits',
				heading:
					'Where Capacities shines, and where closed cloud storage shows',
				paragraphs: [
					'Capacities makes object-based personal knowledge management approachable without forcing you to build schemas from scratch. Out of the box, daily notes sit beside typed objects (Books, Meetings, Podcasts, Films, Projects), an interactive graph view, and Mobile App 2.0 on iOS and Android. Its free Basic plan gives you unlimited objects and blocks (with 5 GB of initial media storage, then 100 MB per month), and full Markdown plus YAML frontmatter backups let you export your notes cleanly whenever you want.',
					'Capacities Pro also connects well to modern workflows: CalDAV and calendar integrations, task management, whiteboards, smart queries, Readwise sync, a public API, and MCP AI Chat Connectors that let Claude, ChatGPT, or Cursor search and append to your space.',
					'The trade-offs come from Capacities’ cloud-first architecture. Capacities is closed source and explicitly does not offer end-to-end encryption because server-side plaintext powers global search, smart queries, public APIs, and hosted AI. On desktop, Capacities keeps an offline cache inside its own managed store rather than letting you work directly on live .md files, and larger vaults can trigger roughly 2 GB RAM spikes and noticeable lag in its Electron client.',
				],
				figure: {
					src: '/blog/apps/capacities.webp',
					alt: 'Capacities desktop interface showing a daily note with object-type pills, Morning Routine and Personal To-Do checklists, an Agenda block, and a November mini calendar sidebar',
					caption:
						'Capacities on desktop with its daily note, typed object pills, task checklists, agenda timeline, and mini calendar.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'plain-markdown-on-disk',
				heading: 'Live plain Markdown files vs. managed cache and export zips',
				paragraphs: [
					'Exporting Markdown with YAML frontmatter from Capacities is great as an exit hatch, yet your day-to-day notes still live in Capacities’ cloud database and managed local cache. External editors, Git commits, local scripts, and coding agents cannot edit live Capacities files directly on your drive.',
					'Noura flips that storage model. Every note, task, project brief, calendar entry, meeting transcript, and AI conversation is stored directly as an ordinary .md file inside one folder you control. Open any file in VS Code or Neovim, track changes in Git, or back up the folder with rsync while Noura is open or closed. Unchanged notes remain byte-for-byte identical, and stable object IDs survive file moves and renames.',
					'Noura builds a local SQLite search index strictly outside your workspace folder as a disposable cache. Delete every index.sqlite file on disk and Noura reconstructs the exact same workspace state from your Markdown files.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'In Noura, notes, tasks, projects, calendar items, transcripts, and agent memory live directly as plain Markdown files on disk.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'privacy-e2ee-and-rust-speed',
				heading: 'Zero-knowledge E2EE, MIT open source, and native Rust speed',
				paragraphs: [
					'Capacities protects synced data in transit and at rest on its servers, with EU data-routing options, while retaining server-side readability to run search, APIs, and cloud AI. If you store client notes, legal drafts, financial records, or internal company docs, trusting server-side plaintext is a real decision.',
					'Noura encrypts synced workspace bytes on your device before upload so the sync server handles only ciphertext. Both the native Rust desktop app and the official sync server are open source under the MIT license, meaning you can run offline forever with no account, use hosted E2EE sync, or self-host the sync server on SQLite or PostgreSQL at $0 license cost.',
					'Noura’s desktop app is compiled in native Rust with egui via eframe instead of bundling Chromium in Electron. Switching between notes, Calendar, Tasks, and search stays fast without multi-gigabyte memory spikes as your folder grows.',
				],
			},
			{
				id: 'free-tasks-calendar-and-transcription',
				heading:
					'Tasks, Calendar, Projects, and offline transcription with no Pro paywall',
				paragraphs: [
					'In Capacities, free Basic users can write notes and daily entries, while Tasks, Calendar integrations, Smart Queries, Whiteboards, the public API, and MCP AI Chat Connectors sit behind the Pro subscription ($9.99/mo billed annually or $11.99/mo monthly). Capacities also has no built-in offline meeting transcription.',
					'Noura keeps a small Rust core for local files, search, the WYSIWYG Markdown editor, and the local speech kernel. Every workflow beyond notes ships free in the MIT desktop app as an optional, replaceable WebAssembly plugin running inside Wasmtime on the same capability boundary used by third-party Rust and TypeScript plugins. Enable only what each folder needs in Settings > Plugins:',
				],
				bullets: [
					'Calendar renders interactive month, week, and day grids alongside dated tasks without a paid tier.',
					'Tasks gives you Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links back to notes.',
					'Projects adds Board, List, and Files views stored in the same plain Markdown folder.',
					'Dictation and Meeting Transcription capture microphone or system audio locally offline and write Markdown transcripts straight into your folder with zero cloud audio upload.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura native Calendar plugin showing month and schedule views alongside dated workspace tasks inside the Rust desktop app',
					caption:
						'Noura Calendar runs as a built-in WebAssembly plugin with native schedule grids backed by ordinary files in your workspace folder.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-capacities-ai-and-mcp',
				heading:
					'BYOK and Ollama Orbs vs. Capacities Pro+ AI and MCP connectors',
				paragraphs: [
					'Capacities Pro ($9.99/mo annual / $11.99/mo monthly) includes a modest monthly AI budget plus MCP AI Chat Connectors for Claude, ChatGPT, and Cursor. Heavier AI usage requires the Plus add-on at +$8.33/mo annually (+$10/mo monthly), bringing Pro+ to roughly $18.32/mo billed yearly. Capacities also phased out Bring Your Own Key (BYOK), routing built-in AI calls through its own managed provider setup instead.',
					'Noura gives you local noura mcp free in the MIT desktop app, alongside direct plain-file access so external coding agents can work on your folder offline with no cloud connector or subscription.',
					'Inside the app, Noura pairs AI chat with Orbs: long-running agents defined in plain Markdown files that store persistent Markdown memory right inside your workspace folder. An Orb can run on demand, on a schedule, or when a workspace event fires (such as summarizing a meeting transcript and updating your task list right after a call ends).',
					'Security lives in the Rust runtime. Signed per-device Grants bound which folders, tools, and network hosts each Orb can touch. Whenever a run reads untrusted input from the web, a shared edit, or a tool response, Noura enforces the Rule of Two and pauses outbound calls before workspace text can leave your machine. You choose how models run: BYOK API keys, ChatGPT sign-in, or local Ollama models with zero per-seat AI markup.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura Orbs run scheduled and event-driven routines directly on your Markdown folder using BYOK keys, ChatGPT sign-in, or local Ollama models under signed Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'pricing-and-platforms',
				heading: '2026 pricing and platform trade-offs',
				paragraphs: [
					'If you only take notes and never touch Tasks, Calendar, MCP, or AI, Capacities Basic at $0 is generous. Once you turn on Tasks, Calendar, and MCP, Capacities Pro costs $9.99/mo billed yearly ($11.99/mo monthly), Believer starts at $12.49/mo yearly, and adding the Plus AI tier pushes Pro+ to about $18.32/mo yearly.',
					'Noura’s native Rust desktop app is $0, MIT open source, and unlimited offline with Tasks, Projects, Calendar, offline transcription, local noura mcp, and BYOK/ChatGPT/Ollama Orbs included. You only pay if you want hosted end-to-end encrypted sync: Free ($0, 100 MB, 1 workspace, up to 4 members), Standard ($4/mo billed yearly or $5/mo monthly, 1 GB, up to 20 members), and Plus ($8/mo billed yearly or $10/mo monthly, 10 GB, 10 workspaces, up to 20 members), or $0 if you self-host the MIT sync server.',
					'Platform reach is the clearest reason someone chooses Capacities today. Capacities runs on Web, macOS, Windows, Linux, and Mobile App 2.0 for iOS and Android right now. Noura ships native desktop apps for macOS, Windows, and Linux today, with iOS and Android apps planned on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. Capacities',
				paragraphs: [
					'Both apps respect Markdown portability and support MCP workflows. They split on cloud plaintext vs. E2EE, live local files vs. managed caches, pricing walls, and autonomous agents.',
				],
				table: {
					headers: ['Capability', 'Noura', 'Capacities'],
					rows: [
						[
							'License & source',
							'MIT open source (desktop app and sync server)',
							'Closed source, cloud-first SaaS',
						],
						[
							'Storage format',
							'Plain Markdown (.md) files live in one folder; disposable external SQLite cache',
							'Cloud database + managed local cache; full Markdown + YAML frontmatter export/backups',
						],
						[
							'External editors & Git',
							'Direct live editing in VS Code, Neovim, Git, and CLI tools; byte-for-byte stability',
							'No live .md editing on disk; requires export/backup snapshots',
						],
						[
							'Encryption & sync',
							'Zero-knowledge E2EE hosted sync or MIT self-hosted server (SQLite/PostgreSQL)',
							'TLS + encryption at rest; explicitly no E2EE (server-side plaintext powers search & AI)',
						],
						[
							'Desktop runtime',
							'Native Rust + egui (eframe) binary with low memory footprint',
							'Electron desktop app (~2 GB RAM spikes and lag reported on large vaults) + Web app',
						],
						[
							'2026 pricing',
							'Free unlimited desktop (all plugins included); hosted E2EE $0 Free (100 MB), $4/mo yr Standard, $8/mo yr Plus; $0 MIT self-host',
							'Basic $0 (5 GB media then 100 MB/mo); Pro $9.99/mo yr ($11.99 mo); Believer $12.49/mo yr; Plus AI add-on +$8.33/mo yr (~$18.32/mo Pro+)',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in Wasm plugins free per folder: Tasks, Projects (Board, List, Files), Calendar',
							'Tasks, Calendar/CalDAV integrations, Smart Queries, and Whiteboards require Pro ($9.99–$11.99/mo)',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription straight to Markdown',
							'No built-in offline meeting transcription',
						],
						[
							'Object model & Graph',
							'Folder-first Markdown + YAML frontmatter with stable IDs and Wasm plugins',
							'Polished Object Types (Book, Meeting, Podcast, etc.), Daily Notes, Graph View, Readwise sync',
						],
						[
							'AI, MCP & agents',
							'Free local noura mcp + direct folder access + Orbs (Markdown memory, schedules/events, Grants, Rule of Two; BYOK, ChatGPT sign-in, Ollama)',
							'Pro MCP AI Chat Connectors (Claude, ChatGPT, Cursor) + hosted AI assistant (Plus add-on for heavy use; BYOK phased out)',
						],
						[
							'Platforms',
							'Native macOS, Windows, and Linux (iOS & Android on roadmap)',
							'Web, macOS, Windows, Linux, iOS, and Android (Mobile App 2.0)',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which workspace fits how you work',
				paragraphs: [
					'Stay with Capacities if you love typed Object Types with automatic views and a Graph View, rely on Mobile App 2.0 or a browser workspace today, use embedded Whiteboards and Readwise sync, and are comfortable with a closed cloud service without end-to-end encryption.',
					'Choose Noura if you want live plain Markdown files on disk compatible with Git and external editors, zero-knowledge E2EE with MIT self-hosting, native Rust speed without Electron RAM spikes, free built-in Tasks, Calendar, Projects, and offline meeting transcription, and BYOK or local Ollama Orbs running directly on your folder.',
					'Because Capacities exports clean Markdown with YAML frontmatter, testing Noura takes two minutes: download a Capacities Markdown backup, unzip it into a folder on your computer, open that folder in Noura, and turn on the plugins you want in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'Capacities is closed source, cloud-first, and explicitly has no end-to-end encryption; Noura is MIT open source (desktop app and sync server) with zero-knowledge E2EE sync and live plain .md files on disk.',
			'Capacities paywalls Tasks, Calendar, and MCP behind Pro ($9.99/mo annual) and removed BYOK while charging +$8.33/mo for heavy AI; Noura includes Tasks, Projects, Calendar, offline transcription, local noura mcp, and BYOK/ChatGPT/Ollama Orbs free in the desktop app.',
			'Capacities stands out for polished Object Types, Graph View, Whiteboards, Readwise sync, and Mobile App 2.0 today, whereas Noura wins on native Rust speed, real folder ownership, sandboxed WebAssembly plugins, and autonomous local agents.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Obsidian',
				href: '/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Notion',
				href: '/blog/noura-vs-notion/',
			},
			{
				label: 'Connect Claude, Cursor, and local LLMs to Markdown via MCP',
				href: '/blog/connect-claude-cursor-local-llms-to-markdown-via-mcp/',
			},
			{
				label: 'Best Obsidian alternatives',
				href: '/blog/best-obsidian-alternatives/',
			},
		],
		faqs: [
			{
				question: 'Does Capacities offer end-to-end encryption (E2EE)?',
				answer:
					'No. Capacities encrypts data in transit and at rest on its servers, and explicitly does not offer end-to-end encryption because server-side plaintext powers global search, smart queries, public APIs, and hosted AI. Noura encrypts all synced bytes on your device before upload on both its hosted plans and its MIT self-hosted sync server.',
			},
			{
				question:
					'If Capacities exports Markdown + YAML, why does live file storage in Noura matter?',
				answer:
					'Capacities’ Markdown + YAML export is great for backups and migration, yet day-to-day data still lives in a cloud database and managed local cache. In Noura, plain .md files in your folder are the live source of truth, so Git, VS Code, Neovim, rsync, and local coding agents can read and edit your active workspace immediately without running an export.',
			},
			{
				question: 'Does Capacities still support Bring Your Own Key (BYOK) for AI?',
				answer:
					'No. Capacities phased out BYOK in favor of its routed enterprise AI budget included in Pro ($9.99/mo annual), the Plus AI add-on (+$8.33/mo annual, ~$18.32/mo total for Pro+), and Pro MCP AI Chat Connectors. Noura supports BYOK API keys, ChatGPT sign-in, and local Ollama models free in the MIT desktop app.',
			},
			{
				question:
					'How do Capacities MCP AI Chat Connectors compare to Noura Orbs and noura mcp?',
				answer:
					'Capacities Pro lets external clients like Claude, ChatGPT, or Cursor query and append to your cloud space via MCP. Noura includes local noura mcp free, allows direct offline file access on disk, and adds built-in Orbs that run on schedules or workspace events with persistent Markdown memory, signed Grants, and Rule of Two outbound checks.',
			},
			{
				question: 'Can I import my Capacities backup into Noura?',
				answer:
					'Yes. Export a Markdown backup from Capacities (which includes YAML frontmatter), unzip the folder onto your drive, and open it directly in Noura on macOS, Windows, or Linux. Notes, frontmatter, and internal structure stay readable as plain files; Capacities-specific Whiteboards and Smart Queries do not transfer as live views.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-capacities',
		title:
			'Noura vs Capacities : fichiers Markdown, chiffrement E2EE et Tâches gratuites hors du cloud fermé',
		metaTitle: 'Noura vs Capacities : Markdown, E2EE et Orbs | Noura',
		description:
			'Comparez Noura et Capacities : fichiers Markdown locaux, E2EE contre cloud en clair, licence MIT, Tâches/Calendrier/MCP payants, tarifs 2026 et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Capacities offre l’une des applications de prise de notes par objets les plus soignées, réunissant notes journalières, types d’objets, vue graphe, connecteurs MCP sur Pro et exports Markdown propres. Noura suit une voie locale et libre sous licence MIT : fichiers Markdown ordinaires sur disque, synchronisation chiffrée de bout en bout, vitesse Rust native, Tâches, Calendrier et transcription hors ligne gratuits, plus des Orbs compatibles BYOK et Ollama.',
		heroVisual: {
			src: '/blog/noura-vs-capacities.webp',
			alt: 'Visuel comparatif Noura et Capacities présentant les icônes des deux applications côte à côte',
			caption:
				'Capacities organise des espaces cloud autour d’objets typés et de notes journalières. Noura range notes, tâches, projets, calendrier, transcriptions et mémoire d’agents en fichiers Markdown dans un seul dossier local.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'capacities-strengths-and-limits',
				heading:
					'Les points forts de Capacities, et les limites d’un cloud fermé',
				paragraphs: [
					'Capacities rend la prise de notes orientée objets accessible sans demander de concevoir toute une base de données à la main. Dès le départ, les notes journalières côtoient des types d’objets (Livres, Réunions, Podcasts, Films, Projets), une vue graphe interactive et l’application Mobile App 2.0 sur iOS et Android. Son forfait gratuit Basic offre des objets et blocs illimités (avec 5 Go de médias initiaux puis 100 Mo par mois), et ses exports complets en Markdown avec en-têtes YAML évitent de rester bloqué dans un format fermé.',
					'Le forfait Pro complète bien l’ensemble : intégrations calendrier et CalDAV, gestion de tâches, tableaux blancs, requêtes intelligentes, synchronisation Readwise, API publique et connecteurs MCP (AI Chat Connectors) pour relier Claude, ChatGPT ou Cursor à votre espace.',
					'Les limites viennent de son architecture centrée sur le cloud. Capacities est un logiciel fermé et précise ne pas offrir de chiffrement de bout en bout (E2EE), car la lecture en clair côté serveur alimente sa recherche, ses requêtes, son API et son IA hébergée. Sur ordinateur, le mode hors ligne repose sur un cache géré par l’application plutôt que sur de vrais fichiers .md modifiables sur disque, et les gros espaces peuvent provoquer des pics autour de 2 Go de RAM et des ralentissements dans le client Electron.',
				],
				figure: {
					src: '/blog/apps/capacities.webp',
					alt: 'Interface de bureau de Capacities affichant une note journalière avec pastilles de types d’objets, listes de tâches, bloc Agenda et mini-calendrier de novembre',
					caption:
						'Capacities sur ordinateur avec sa note journalière, ses pastilles d’objets typés, ses listes de tâches, son agenda et son mini-calendrier.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'plain-markdown-on-disk',
				heading: 'Fichiers Markdown vivants sur disque contre cache géré et sauvegardes',
				paragraphs: [
					'L’export Markdown avec YAML de Capacities constitue une bonne porte de sortie, mais au quotidien vos notes vivent dans une base cloud et un cache interne. Impossible de modifier directement vos fichiers Capacities actifs avec un éditeur externe, un commit Git, un script ou un agent de code local.',
					'Noura renverse cette logique. Chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et conversation IA réside directement comme fichier .md ordinaire dans un dossier sur votre disque. Ouvrez n’importe quel fichier dans VS Code ou Neovim, suivez vos changements dans Git ou sauvegardez le dossier avec rsync que Noura soit ouvert ou fermé. Les notes inchangées restent identiques octet pour octet, et des identifiants stables survivent aux déplacements et renommages.',
					'Noura maintient un index SQLite local pour la recherche plein texte, strictement hors du dossier de travail comme cache jetable. Supprimez chaque fichier index.sqlite sur votre disque et Noura reconstruit exactement le même espace à partir de vos fichiers Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Dans Noura, notes, tâches, projets, calendrier, transcriptions et mémoire d’agents vivent directement comme fichiers Markdown ordinaires sur votre disque.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'privacy-e2ee-and-rust-speed',
				heading: 'Chiffrement E2EE, licence MIT et réactivité native en Rust',
				paragraphs: [
					'Capacities chiffre les échanges en transit et les données au repos sur ses serveurs, avec des options d’hébergement en Europe, tout en gardant un accès technique au texte en clair pour faire tourner sa recherche, ses API et son IA. Si vous y rangez des dossiers clients, des notes juridiques, des comptes ou la documentation d’une entreprise, ce choix pèse dans la balance.',
					'Noura chiffre chaque octet synchronisé sur votre appareil avant l’envoi, de sorte que le serveur ne manipule que des données chiffrées. L’application de bureau Rust et le serveur de synchronisation officiel sont tous deux publiés sous licence MIT : vous pouvez travailler hors ligne sans compte pour toujours, utiliser la synchronisation chiffrée hébergée ou auto-héberger le serveur sur SQLite ou PostgreSQL gratuitement.',
					'L’application est compilée en Rust natif avec egui via eframe plutôt que d’embarquer Chromium dans Electron. Passer des notes au Calendrier, aux Tâches ou à la recherche reste rapide, sans pics de mémoire de plusieurs gigaoctets quand votre dossier grandit.',
				],
			},
			{
				id: 'free-tasks-calendar-and-transcription',
				heading:
					'Tâches, Calendrier, Projets et transcription hors ligne sans abonnement Pro',
				paragraphs: [
					'Dans Capacities, le forfait gratuit Basic couvre la prise de notes et les entrées journalières, tandis que les Tâches, les intégrations Calendrier, les requêtes intelligentes, les tableaux blancs, l’API publique et les connecteurs MCP exigent le forfait Pro (9,99 $/mois en annuel ou 11,99 $/mois au mois). Capacities n’inclut pas non plus de transcription locale de réunions.',
					'Noura s’appuie sur un noyau Rust léger pour les fichiers locaux, la recherche, l’éditeur Markdown visuel et le moteur vocal local. Chaque module au-delà des notes est livré gratuitement dans l’application MIT sous forme d’extension WebAssembly optionnelle et remplaçable dans Wasmtime, sur la même frontière de permissions que les extensions tierces en Rust ou en TypeScript. Activez chaque module dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Calendrier affiche des grilles interactives mois, semaine et jour avec vos tâches datées sans forfait payant.',
					'Tâches regroupe les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Tout (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets ajoute des vues Tableau (Board), Liste (List) et Fichiers (Files) enregistrées dans le même dossier Markdown.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système hors ligne sur votre ordinateur et écrivent directement un compte rendu Markdown dans votre dossier, sans envoi vers un nuage.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Extension native Calendrier de Noura affichant les grilles mensuelle et hebdomadaire avec les tâches datées dans l’application Rust',
					caption:
						'Noura Calendrier fonctionne comme une extension WebAssembly intégrée avec des grilles natives adossées aux fichiers ordinaires de votre dossier.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-capacities-ai-and-mcp',
				heading:
					'Des Orbs BYOK et Ollama face à Capacities Pro+ et aux connecteurs MCP',
				paragraphs: [
					'Capacities Pro (9,99 $/mois annuel ou 11,99 $/mois mensuel) inclut un budget IA mensuel de base ainsi que les connecteurs MCP pour Claude, ChatGPT et Cursor. Pour un usage IA soutenu, il faut ajouter l’option Plus à +8,33 $/mois annuel (+10 $/mois mensuel), ce qui porte Pro+ autour de 18,32 $/mois en facturation annuelle. Capacities a par ailleurs retiré la prise en charge des clés API personnelles (BYOK) au profit de son routage hébergé.',
					'Noura inclut gratuitement noura mcp en local dans son application MIT, en plus de l’accès direct aux fichiers Markdown sur disque afin que des agents de code travaillent hors ligne sans connecteur cloud ni abonnement.',
					'À l’intérieur de l’application, Noura associe le chat IA aux Orbs : des agents durables définis dans de simples fichiers Markdown qui conservent leur mémoire persistante en Markdown dans votre dossier. Un Orb se déclenche à la demande, selon un horaire ou sur un événement du dossier (par exemple résumer une transcription de réunion et mettre à jour vos tâches dès la fin d’un appel).',
					'La sécurité repose sur le moteur Rust. Des autorisations signées par appareil (Grants) bornent les dossiers, outils et hôtes réseau accessibles à chaque Orb. Dès qu’une exécution lit une entrée non fiable provenant du web, d’une modification partagée ou d’un outil, Noura applique la règle de deux (Rule of Two) et suspend tout appel sortant avant qu’un texte de votre dossier ne quitte l’appareil. Vous choisissez librement vos modèles : clés API personnelles (BYOK), connexion ChatGPT ou modèles locaux Ollama, sans majoration IA par siège.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface IA et Orbs de Noura travaillant directement sur les fichiers Markdown locaux sous contrôle de permissions explicites',
					caption:
						'Les Orbs de Noura exécutent des routines planifiées ou déclenchées sur votre dossier Markdown avec clés BYOK, connexion ChatGPT ou Ollama local, encadrés par des Grants signés et la règle de deux.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'pricing-and-platforms',
				heading: 'Tarifs 2026 et couverture des plateformes',
				paragraphs: [
					'Si vous prenez uniquement des notes sans utiliser Tâches, Calendrier, MCP ni l’IA, le forfait gratuit Basic de Capacities est généreux. Dès que ces fonctions entrent dans votre quotidien, Capacities Pro coûte 9,99 $/mois en annuel (11,99 $/mois au mois), Believer démarre à 12,49 $/mois en annuel, et l’option Plus porte Pro+ autour de 18,32 $/mois en annuel.',
					'L’application de bureau Rust de Noura est gratuite, libre sous licence MIT et illimitée hors ligne avec Tâches, Projets, Calendrier, transcription hors ligne, noura mcp local et Orbs BYOK/ChatGPT/Ollama inclus. Vous payez uniquement si vous choisissez la synchronisation E2EE hébergée : Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres), ou 0 $ en auto-hébergeant le serveur MIT.',
					'La disponibilité mobile reste la meilleure raison de choisir Capacities aujourd’hui. Capacities tourne déjà sur le Web, macOS, Windows, Linux ainsi que sur iOS et Android avec Mobile App 2.0. Noura propose aujourd’hui des applications natives sur macOS, Windows et Linux, tandis que les versions iOS et Android suivent sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs Capacities',
				paragraphs: [
					'Les deux outils facilitent l’export Markdown et prennent en charge MCP. Ils se séparent sur le chiffrement E2EE, les fichiers locaux en direct, les fonctions payantes et les agents autonomes.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Capacities'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT libre (application de bureau et serveur de synchro)',
							'Code fermé, service SaaS cloud',
						],
						[
							'Format de stockage',
							'Fichiers Markdown (.md) vivants dans un dossier ; cache SQLite externe jetable',
							'Base cloud + cache local géré ; export et sauvegardes complètes en Markdown + YAML',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe dans VS Code, Neovim, Git et en CLI ; stabilité octet pour octet',
							'Pas d’édition directe en .md sur disque ; passe par des archives d’export',
						],
						[
							'Chiffrement et synchro',
							'Synchro E2EE zéro-connaissance hébergée ou serveur MIT auto-hébergé (SQLite/PostgreSQL)',
							'TLS + chiffrement au repos ; pas de E2EE (texte en clair côté serveur pour recherche et IA)',
						],
						[
							'Moteur de bureau',
							'Binaire natif Rust + egui (eframe) à empreinte mémoire modérée',
							'Client Electron (pics autour de 2 Go de RAM et lenteurs signalés sur gros espaces) + Web',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité (toutes extensions incluses) ; E2EE hébergée 0 $ Gratuit (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus ; 0 $ auto-hébergé MIT',
							'Basic 0 $ (5 Go médias puis 100 Mo/mois) ; Pro 9,99 $/mois an (11,99 $ mois) ; Believer 12,49 $/mois an ; option IA Plus +8,33 $/mois an (~18,32 $/mois Pro+)',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm gratuites par dossier : Tâches, Projets (Tableau, Liste, Fichiers), Calendrier',
							'Tâches, intégrations Calendrier/CalDAV, requêtes intelligentes et tableaux blancs réservés à Pro (9,99–11,99 $/mois)',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées vers Markdown',
							'Aucune transcription locale de réunions intégrée',
						],
						[
							'Modèle d’objets et graphe',
							'Dossiers Markdown + en-têtes YAML avec identifiants stables et extensions Wasm',
							'Types d’objets soignés (Livre, Réunion, Podcast, etc.), notes journalières, vue graphe, synchro Readwise',
						],
						[
							'IA, MCP et agents',
							'noura mcp local gratuit + accès direct au dossier + Orbs (mémoire Markdown, horaires/événements, Grants, règle de deux ; BYOK, ChatGPT, Ollama)',
							'Connecteurs MCP sur Pro (Claude, ChatGPT, Cursor) + assistant IA hébergé (option Plus pour usage soutenu ; BYOK retiré)',
						],
						[
							'Plateformes',
							'macOS, Windows et Linux natifs (iOS et Android sur la feuille de route)',
							'Web, macOS, Windows, Linux, iOS et Android (Mobile App 2.0)',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon de travailler',
				paragraphs: [
					'Gardez Capacities si vous appréciez les Types d’objets avec vues automatiques et vue graphe, si vous comptez sur Mobile App 2.0 ou l’accès Web dès aujourd’hui, si vous utilisez les tableaux blancs intégrés et Readwise, et si un service cloud sans chiffrement de bout en bout vous convient.',
					'Choisissez Noura si vous voulez de vrais fichiers Markdown sur disque compatibles avec Git et vos éditeurs habituels, un chiffrement E2EE zéro-connaissance avec auto-hébergement MIT possible, la vitesse native de Rust sans pics de RAM Electron, des Tâches, Calendrier, Projets et transcription hors ligne gratuits, et des Orbs BYOK ou Ollama qui travaillent directement dans votre dossier.',
					'Comme Capacities exporte proprement en Markdown avec en-têtes YAML, tester Noura prend deux minutes : téléchargez une sauvegarde Markdown depuis Capacities, décompressez-la dans un dossier sur votre ordinateur, ouvrez ce dossier dans Noura et activez les extensions utiles dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'Capacities est fermé, centré sur le cloud et sans chiffrement de bout en bout ; Noura est libre sous licence MIT (client et serveur) avec synchro E2EE zéro-connaissance et fichiers .md vivants sur disque.',
			'Capacities réserve Tâches, Calendrier et MCP au forfait Pro (9,99 $/mois annuel), a retiré BYOK et facture +8,33 $/mois pour l’option IA Plus ; Noura inclut Tâches, Projets, Calendrier, transcription hors ligne, noura mcp local et Orbs BYOK/ChatGPT/Ollama gratuitement.',
			'Capacities brille par ses Types d’objets, sa vue graphe, ses tableaux blancs, Readwise et Mobile App 2.0 aujourd’hui, tandis que Noura l’emporte sur la vitesse native Rust, la maîtrise du dossier, les extensions WebAssembly et les agents locaux autonomes.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Obsidian',
				href: '/fr/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs Notion',
				href: '/fr/blog/noura-vs-notion/',
			},
			{
				label: 'Connecter Claude, Cursor et vos LLM locaux au Markdown via MCP',
				href: '/fr/blog/connect-claude-cursor-local-llms-to-markdown-via-mcp/',
			},
			{
				label: 'Meilleures alternatives à Obsidian',
				href: '/fr/blog/best-obsidian-alternatives/',
			},
		],
		faqs: [
			{
				question: 'Capacities propose-t-il le chiffrement de bout en bout (E2EE) ?',
				answer:
					'Non. Capacities chiffre les données en transit et au repos sur ses serveurs et indique ne pas offrir de chiffrement de bout en bout, car le texte en clair côté serveur permet d’alimenter la recherche, les requêtes intelligentes, les API publiques et l’IA hébergée. Noura chiffre chaque octet sur votre appareil avant l’envoi, tant sur ses forfaits hébergés que sur son serveur auto-hébergé MIT.',
			},
			{
				question:
					'Si Capacities exporte en Markdown + YAML, que change le stockage direct de Noura ?',
				answer:
					'L’export Markdown + YAML de Capacities facilite les sauvegardes et la migration, mais au quotidien vos données restent dans une base cloud et un cache interne. Dans Noura, les fichiers .md de votre dossier font directement foi : Git, VS Code, Neovim, rsync et vos agents de code locaux lisent et modifient votre espace actif sans étape d’export.',
			},
			{
				question:
					'Capacities prend-il encore en charge les clés API personnelles (BYOK) ?',
				answer:
					'Non. Capacities a abandonné le mode BYOK au profit d’un budget IA géré dans Pro (9,99 $/mois annuel), de l’option Plus (+8,33 $/mois annuel, soit environ 18,32 $/mois en Pro+) et des connecteurs MCP sur Pro. Noura prend en charge vos clés BYOK, la connexion ChatGPT et les modèles locaux Ollama gratuitement dans son application MIT.',
			},
			{
				question:
					'Comment les connecteurs MCP de Capacities se comparent-ils aux Orbs et à noura mcp ?',
				answer:
					'Capacities Pro permet à Claude, ChatGPT ou Cursor d’interroger et de compléter votre espace cloud via MCP. Noura offre gratuitement noura mcp en local, autorise l’accès direct aux fichiers hors ligne et ajoute les Orbs : des agents durables planifiés ou déclenchés par événements avec mémoire Markdown persistante, Grants signés et règle de deux.',
			},
			{
				question: 'Puis-je importer ma sauvegarde Capacities dans Noura ?',
				answer:
					'Oui. Exportez une sauvegarde Markdown depuis Capacities (avec ses en-têtes YAML), décompressez le dossier sur votre disque et ouvrez-le directement dans Noura sur macOS, Windows ou Linux. Vos notes, métadonnées et liens restent lisibles en fichiers ordinaires ; les tableaux blancs et requêtes dynamiques propres à Capacities ne sont pas repris comme vues actives.',
			},
		],
	},
	es: {
		slug: 'noura-vs-capacities',
		title:
			'Noura vs. Capacities: Markdown plano, E2EE y Tareas gratis fuera de la nube cerrada',
		metaTitle: 'Noura vs. Capacities: Markdown plano, E2EE y Orbs | Noura',
		description:
			'Compara Noura y Capacities: archivos Markdown planos, E2EE frente a texto claro en la nube, licencia MIT, Tareas/Calendario/MCP de pago, precios 2026 y Orbs.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Capacities es una de las aplicaciones de notas por objetos más accesibles, con notas diarias, objetos tipados, vista de grafo, conectores MCP en Pro y una exportación limpia a Markdown. Noura sigue un enfoque local y de código abierto bajo licencia MIT: archivos Markdown comunes en disco, sincronización cifrada de extremo a extremo, velocidad nativa en Rust, Tareas, Calendario y transcripción sin conexión gratis, y Orbs compatibles con BYOK u Ollama.',
		heroVisual: {
			src: '/blog/noura-vs-capacities.webp',
			alt: 'Gráfico comparativo de Noura y Capacities con los íconos de ambas aplicaciones lado a lado',
			caption:
				'Capacities organiza espacios sincronizados en la nube alrededor de objetos tipados y notas diarias. Noura guarda notas, tareas, proyectos, calendario, transcripciones y memoria de agentes como archivos Markdown en una carpeta local.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'capacities-strengths-and-limits',
				heading:
					'Dónde destaca Capacities y dónde se nota la nube cerrada',
				paragraphs: [
					'Capacities vuelve accesible la gestión personal del conocimiento por objetos sin obligarte a diseñar esquemas desde cero. Desde el primer día reúne notas diarias, objetos tipados (Libros, Reuniones, Podcasts, Películas, Proyectos), una vista de grafo interactiva y Mobile App 2.0 en iOS y Android. Su plan gratuito Basic ofrece objetos y bloques ilimitados (con 5 GB iniciales de multimedia y luego 100 MB al mes), y los respaldos completos en Markdown con frontmatter YAML te permiten exportar tus notas limpiamente cuando quieras.',
					'Capacities Pro también se integra bien con flujos modernos: CalDAV y calendarios, gestión de tareas, pizarras, consultas inteligentes, sincronización con Readwise, API pública y conectores MCP (AI Chat Connectors) para que Claude, ChatGPT o Cursor busquen y añadan contenido a tu espacio.',
					'Los compromisos provienen de su arquitectura centrada en la nube. Capacities es de código cerrado y declara explícitamente que no ofrece cifrado de extremo a extremo, ya que necesita texto en claro en sus servidores para ejecutar búsqueda global, consultas inteligentes, API pública e IA alojada. En escritorio guarda una caché sin conexión dentro de su propio almacén gestionado en vez de dejarte trabajar sobre archivos .md vivos, y las bóvedas grandes pueden disparar picos cercanos a 2 GB de RAM y lentitud en su cliente Electron.',
				],
				figure: {
					src: '/blog/apps/capacities.webp',
					alt: 'Interfaz de escritorio de Capacities mostrando una nota diaria con etiquetas de tipos de objeto, listas de tareas, bloque de Agenda y minicalendario de noviembre',
					caption:
						'Capacities en escritorio con su nota diaria, etiquetas de objetos tipados, listas de tareas, agenda y minicalendario.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'plain-markdown-on-disk',
				heading: 'Archivos Markdown vivos frente a caché gestionada y archivos zip de exportación',
				paragraphs: [
					'Exportar Markdown con frontmatter YAML desde Capacities funciona muy bien como salida de emergencia, pero tus notas del día a día siguen viviendo en la base de datos en la nube y en una caché local interna. Editores externos, commits de Git, scripts locales y agentes de programación no pueden modificar tus archivos activos de Capacities directamente en disco.',
					'Noura invierte ese modelo de almacenamiento. Cada nota, tarea, ficha de proyecto, evento de calendario, transcripción de reunión y conversación de IA se guarda directamente como un archivo .md común dentro de una carpeta bajo tu control. Abre cualquier archivo en VS Code o Neovim, versiona cambios en Git o respalda la carpeta con rsync con Noura abierto o cerrado. Las notas sin cambios permanecen idénticas byte por byte y los identificadores estables sobreviven a movimientos y renombrados.',
					'Noura construye un índice SQLite local para búsquedas rápidas de texto completo, estrictamente fuera de la carpeta de trabajo como caché desechable. Borra cada archivo index.sqlite del disco y Noura reconstruye el mismo estado exacto desde tus archivos Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando carpetas Markdown junto a una nota abierta en el editor nativo en Rust',
					caption:
						'En Noura, notas, tareas, proyectos, calendario, transcripciones y memoria de agentes viven directamente como archivos Markdown planos en tu disco.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'privacy-e2ee-and-rust-speed',
				heading: 'Cifrado E2EE de conocimiento cero, licencia MIT y velocidad nativa en Rust',
				paragraphs: [
					'Capacities protege los datos sincronizados en tránsito y en reposo en sus servidores, con opciones de enrutamiento en la UE, pero mantiene acceso en claro en servidor para su búsqueda, API e IA en la nube. Si guardas notas de clientes, borradores legales, registros financieros o documentación interna, confiar texto en claro al servidor es una decisión relevante.',
					'Noura cifra los bytes sincronizados en tu dispositivo antes de subirlos para que el servidor solo maneje texto cifrado. Tanto la app nativa en Rust como el servidor oficial de sincronización tienen licencia MIT: puedes trabajar sin conexión y sin cuenta para siempre, usar la sincronización E2EE alojada o autoalojar el servidor en SQLite o PostgreSQL sin costo de licencia.',
					'La aplicación de escritorio de Noura está compilada en Rust nativo con egui sobre eframe en lugar de empaquetar Chromium con Electron. Cambiar entre notas, Calendario, Tareas y búsqueda se mantiene ágil sin picos de varios gigabytes de memoria al crecer tu carpeta.',
				],
			},
			{
				id: 'free-tasks-calendar-and-transcription',
				heading:
					'Tareas, Calendario, Proyectos y transcripción sin conexión sin muro de pago Pro',
				paragraphs: [
					'En Capacities, el plan gratuito Basic permite escribir notas y entradas diarias, pero Tareas, integraciones de Calendario, Consultas inteligentes, Pizarras, la API pública y los conectores MCP quedan detrás de la suscripción Pro ($9.99/mes facturado anual o $11.99/mes mensual). Capacities tampoco incluye transcripción de reuniones sin conexión.',
					'Noura mantiene un núcleo compacto en Rust para archivos locales, búsqueda, el editor Markdown visual y el motor de voz local. Cada flujo adicional viene gratis en la app MIT como un plugin WebAssembly opcional y reemplazable en Wasmtime, bajo el mismo límite de permisos usado por plugins de terceros en Rust y TypeScript. Activa solo lo que cada carpeta necesita en Configuración > Plugins:',
				],
				bullets: [
					'Calendario muestra cuadrículas interactivas de mes, semana y día junto a tareas con fecha sin suscripción de pago.',
					'Tareas ofrece vistas de Hoy, Próximos 7 días, Todas y Mis listas con vencimientos, prioridades y enlaces directos a tus notas.',
					'Proyectos añade vistas de Tablero, Lista y Archivos guardadas en la misma carpeta Markdown.',
					'Dictado y Transcripción de reuniones capturan el micrófono o el audio del sistema sin conexión en tu equipo y escriben transcripciones en Markdown directo en tu carpeta, sin subir audio a la nube.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Plugin nativo de Calendario de Noura mostrando vistas de mes y agenda junto a tareas con fecha dentro de la app de escritorio en Rust',
					caption:
						'Noura Calendario corre como un plugin WebAssembly integrado con cuadrículas nativas respaldadas por archivos comunes de tu carpeta.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-capacities-ai-and-mcp',
				heading:
					'Orbs con BYOK y Ollama frente a Capacities Pro+ AI y conectores MCP',
				paragraphs: [
					'Capacities Pro ($9.99/mes anual o $11.99/mes mensual) incluye un presupuesto mensual modesto de IA y conectores MCP para Claude, ChatGPT y Cursor. Un uso intensivo de IA exige el complemento Plus por +$8.33/mes anual (+$10/mes mensual), lo que lleva Pro+ a unos $18.32/mes facturado anual. Capacities también retiró el soporte para clave API propia (BYOK) y enruta todas las llamadas integradas a través de sus proveedores gestionados.',
					'Noura incluye noura mcp local gratis en su app MIT, junto con acceso directo a archivos planos para que agentes externos trabajen sobre tu carpeta sin conexión, sin conector en la nube y sin suscripción.',
					'Dentro de la app, Noura combina el chat de IA con Orbs: agentes persistentes definidos en archivos Markdown comunes que guardan su memoria en Markdown dentro de tu carpeta. Un Orb puede correr bajo demanda, por horario o ante un evento del espacio de trabajo (como resumir una transcripción y actualizar tu lista de tareas apenas termina una llamada).',
					'La seguridad se aplica en el entorno de ejecución en Rust. Los Grants firmados por dispositivo limitan qué carpetas, herramientas y servidores de red puede tocar cada Orb. Cuando una ejecución lee contenido no confiable de la web, una edición compartida o una herramienta, Noura aplica la Regla de dos (Rule of Two) y pausa las llamadas salientes antes de que texto del espacio salga de tu equipo. Tú eliges cómo corren los modelos: claves API propias (BYOK), inicio de sesión de ChatGPT o modelos locales de Ollama, sin recargo por asiento.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat de IA y Orbs de Noura trabajando directamente sobre archivos Markdown locales bajo permisos explícitos',
					caption:
						'Los Orbs de Noura ejecutan rutinas programadas y por eventos directo en tu carpeta Markdown usando claves BYOK, ChatGPT o Ollama local bajo Grants firmados y controles de la Regla de dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'pricing-and-platforms',
				heading: 'Precios 2026 y balance de plataformas',
				paragraphs: [
					'Si solo tomas notas y no usas Tareas, Calendario, MCP ni IA, Capacities Basic por $0 resulta generoso. En cuanto activas Tareas, Calendario y MCP, Capacities Pro cuesta $9.99/mes facturado anual ($11.99/mes mensual), Believer parte de $12.49/mes anual y sumar el complemento Plus AI lleva Pro+ a unos $18.32/mes anual.',
					'La app nativa en Rust de Noura cuesta $0, es código abierto MIT e ilimitada sin conexión con Tareas, Proyectos, Calendario, transcripción sin conexión, noura mcp local y Orbs con BYOK/ChatGPT/Ollama incluidos. Solo pagas si eliges sincronización alojada E2EE: Free ($0, 100 MB, 1 espacio, hasta 4 miembros), Standard ($4/mes anual o $5/mes mensual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual o $10/mes mensual, 10 GB, 10 espacios, hasta 20 miembros), o $0 si autoalojas el servidor MIT.',
					'El alcance de plataformas es la razón más clara para elegir Capacities hoy. Capacities funciona ya en Web, macOS, Windows, Linux y Mobile App 2.0 para iOS y Android. Noura ofrece apps nativas de escritorio para macOS, Windows y Linux hoy, con iOS y Android planificados en la hoja de ruta.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa lado a lado: Noura vs. Capacities',
				paragraphs: [
					'Ambas aplicaciones respetan la portabilidad Markdown y admiten flujos MCP. Se separan en texto claro en la nube frente a E2EE, archivos locales vivos frente a caché gestionada, funciones de pago y agentes autónomos.',
				],
				table: {
					headers: ['Criterio', 'Noura', 'Capacities'],
					rows: [
						[
							'Licencia y código',
							'Código abierto MIT (app de escritorio y servidor de sincronización)',
							'Código cerrado, SaaS centrado en la nube',
						],
						[
							'Formato de almacenamiento',
							'Archivos Markdown (.md) vivos en una carpeta; caché SQLite externa desechable',
							'Base de datos en la nube + caché local gestionada; exportación y respaldos completos en Markdown + frontmatter YAML',
						],
						[
							'Editores externos y Git',
							'Edición en vivo en VS Code, Neovim, Git y herramientas CLI; estabilidad byte por byte',
							'Sin edición en vivo de .md en disco; depende de archivos de exportación y respaldo',
						],
						[
							'Cifrado y sincronización',
							'Sincronización E2EE de conocimiento cero alojada o servidor MIT autoalojado (SQLite/PostgreSQL)',
							'TLS + cifrado en reposo; explícitamente sin E2EE (texto en claro en servidor para búsqueda e IA)',
						],
						[
							'Motor de escritorio',
							'Binario nativo en Rust + egui (eframe) con bajo consumo de memoria',
							'App de escritorio Electron (picos reportados de ~2 GB de RAM y lentitud en bóvedas grandes) + app Web',
						],
						[
							'Precios en 2026',
							'Escritorio gratuito ilimitado (todos los plugins incluidos); E2EE alojado $0 Free (100 MB), $4/mes anual Standard, $8/mes anual Plus; $0 autoalojado MIT',
							'Basic $0 (5 GB multimedia luego 100 MB/mes); Pro $9.99/mes anual ($11.99 mes); Believer $12.49/mes anual; complemento Plus AI +$8.33/mes anual (~$18.32/mes Pro+)',
						],
						[
							'Tareas, Proyectos y Calendario',
							'Plugins Wasm integrados gratis por carpeta: Tareas, Proyectos (Tablero, Lista, Archivos), Calendario',
							'Tareas, integraciones de Calendario/CalDAV, Consultas inteligentes y Pizarras requieren Pro ($9.99–$11.99/mes)',
						],
						[
							'Voz y transcripción',
							'Dictado y Transcripción de reuniones sin conexión directo a Markdown',
							'Sin transcripción de reuniones sin conexión integrada',
						],
						[
							'Modelo de objetos y grafo',
							'Markdown en carpetas + frontmatter YAML con IDs estables y plugins Wasm',
							'Tipos de objeto cuidados (Libro, Reunión, Podcast, etc.), Notas diarias, vista de grafo y sincronización con Readwise',
						],
						[
							'IA, MCP y agentes',
							'noura mcp local gratis + acceso directo a carpeta + Orbs (memoria Markdown, horarios/eventos, Grants, Regla de dos; BYOK, ChatGPT, Ollama)',
							'Conectores MCP de chat IA en Pro (Claude, ChatGPT, Cursor) + asistente IA alojado (complemento Plus para uso intensivo; BYOK retirado)',
						],
						[
							'Plataformas',
							'macOS, Windows y Linux nativos (iOS y Android en la hoja de ruta)',
							'Web, macOS, Windows, Linux, iOS y Android (Mobile App 2.0)',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Qué espacio de trabajo encaja contigo',
				paragraphs: [
					'Quédate en Capacities si te encantan los Tipos de objeto con vistas automáticas y la vista de grafo, dependes hoy de Mobile App 2.0 o del acceso web, usas pizarras integradas y Readwise, y te sientes cómodo con un servicio en la nube cerrado sin cifrado de extremo a extremo.',
					'Elige Noura si quieres archivos Markdown vivos en disco compatibles con Git y editores externos, cifrado E2EE de conocimiento cero con autoalojamiento MIT, velocidad nativa en Rust sin picos de RAM de Electron, Tareas, Calendario, Proyectos y transcripción de reuniones sin conexión gratis, y Orbs con BYOK u Ollama local trabajando sobre tu carpeta.',
					'Como Capacities exporta Markdown limpio con frontmatter YAML, probar Noura toma dos minutos: descarga un respaldo Markdown desde Capacities, descomprímelo en una carpeta de tu equipo, ábrela en Noura y activa los plugins que prefieras en Configuración > Plugins.',
				],
			},
		],
		takeaways: [
			'Capacities es de código cerrado, centrado en la nube y explícitamente sin cifrado de extremo a extremo; Noura es código abierto MIT (app de escritorio y servidor) con sincronización E2EE de conocimiento cero y archivos .md vivos en disco.',
			'Capacities restringe Tareas, Calendario y MCP a Pro ($9.99/mes anual), retiró BYOK y cobra +$8.33/mes por uso intensivo de IA; Noura incluye Tareas, Proyectos, Calendario, transcripción sin conexión, noura mcp local y Orbs con BYOK/ChatGPT/Ollama gratis.',
			'Capacities sobresale por sus Tipos de objeto, vista de grafo, pizarras, Readwise y Mobile App 2.0 hoy, mientras Noura destaca por velocidad nativa en Rust, control real de carpetas, plugins WebAssembly aislados y agentes locales autónomos.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Obsidian',
				href: '/es/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Notion',
				href: '/es/blog/noura-vs-notion/',
			},
			{
				label: 'Conecta Claude, Cursor y LLMs locales a Markdown mediante MCP',
				href: '/es/blog/connect-claude-cursor-local-llms-to-markdown-via-mcp/',
			},
			{
				label: 'Mejores alternativas a Obsidian',
				href: '/es/blog/best-obsidian-alternatives/',
			},
		],
		faqs: [
			{
				question: '¿Capacities ofrece cifrado de extremo a extremo (E2EE)?',
				answer:
					'No. Capacities cifra los datos en tránsito y en reposo en sus servidores, y aclara que no ofrece cifrado de extremo a extremo porque necesita texto en claro en servidor para búsqueda global, consultas inteligentes, API pública e IA alojada. Noura cifra cada byte en tu dispositivo antes de subirlo tanto en sus planes alojados como en su servidor MIT autoalojado.',
			},
			{
				question:
					'Si Capacities exporta Markdown + YAML, ¿por qué importa el almacenamiento en vivo de Noura?',
				answer:
					'La exportación Markdown + YAML de Capacities sirve muy bien para respaldos y migración, pero tus datos diarios siguen en una base de datos en la nube y una caché local interna. En Noura, los archivos .md de tu carpeta son la fuente viva, así que Git, VS Code, Neovim, rsync y agentes de código locales leen y editan tu espacio de inmediato sin exportar.',
			},
			{
				question: '¿Capacities sigue soportando clave API propia (BYOK) para IA?',
				answer:
					'No. Capacities eliminó BYOK para pasar a su presupuesto de IA enrutado en Pro ($9.99/mes anual), el complemento Plus AI (+$8.33/mes anual, unos $18.32/mes en Pro+) y los conectores MCP en Pro. Noura soporta claves BYOK, inicio de sesión de ChatGPT y modelos locales de Ollama gratis en la app MIT.',
			},
			{
				question:
					'¿Cómo se comparan los conectores MCP de Capacities con los Orbs y noura mcp?',
				answer:
					'Capacities Pro permite que clientes externos como Claude, ChatGPT o Cursor consulten y añadan notas en tu espacio en la nube vía MCP. Noura incluye noura mcp local gratis, permite acceso directo sin conexión a archivos en disco y añade Orbs integrados que corren por horarios o eventos con memoria Markdown persistente, Grants firmados y controles salientes de la Regla de dos.',
			},
			{
				question: '¿Puedo importar mi respaldo de Capacities en Noura?',
				answer:
					'Sí. Exporta un respaldo Markdown desde Capacities (incluye frontmatter YAML), descomprime la carpeta en tu disco y ábrela directamente en Noura en macOS, Windows o Linux. Notas, frontmatter y estructura interna quedan legibles como archivos planos; las Pizarras y Consultas inteligentes propias de Capacities no se transfieren como vistas vivas.',
			},
		],
	},
};
