import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-evernote',
		title:
			'Noura vs. Evernote: Plain Markdown Files, E2EE Sync, and Orbs Without the $250/yr Lock-In',
		metaTitle: 'Noura vs. Evernote: Plain Markdown, E2EE & Orbs | Noura',
		description:
			'Compare Noura and Evernote v11 on plain Markdown vs. .enex lock-in, 2026 Starter and Advanced pricing, E2EE sync, Linux support, offline transcription, and Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Under Bending Spoons, Evernote v11 fixed much of its older sync drift and still pairs a strong Web Clipper with OCR across PDFs, photos, and handwriting. Those upgrades arrived alongside a 50-note free cap, a $99/yr Starter ceiling of 1,000 notes, and a $249.99/yr Advanced tier. Noura takes another path: plain Markdown files in one folder on disk, a native Rust desktop app under the MIT license, end-to-end encrypted sync, offline transcription, and local Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-evernote.webp',
			alt: 'Noura vs. Evernote comparison graphic showing the Noura and Evernote app icons side by side',
			caption:
				'Evernote keeps notebooks inside a proprietary cloud database backed by tiered subscriptions. Noura stores notes, tasks, projects, calendar entries, transcripts, and agent memory as plain Markdown files in one folder.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'evernote-v11-strengths-and-lock-in',
				heading: 'What Evernote v11 gets right, and where the walls sit',
				paragraphs: [
					'Evernote deserves a fair reading in 2026. Under Bending Spoons, the v11 architecture stabilized real-time sync and cut down the duplicate-note bugs that frustrated long-time users a few years ago. Its Web Clipper remains one of the fastest ways to save clean web pages into a notebook, and its OCR indexes text inside scanned receipts, PDFs, photos, and handwritten pages reliably. Evernote also bundles built-in Tasks, two-way Google and Outlook Calendar integration, AI Search, and cloud AI Transcribe.',
					'The friction shows up in file ownership and pricing. Every note lives inside Evernote’s proprietary cloud database, and there is still no native Markdown export. Leaving Evernote means exporting .enex XML archives, HTML, or PDFs and running a third-party converter to get usable Markdown back. On desktop, Linux still has no official native app, leaving Linux users on the web client or a PWA.',
					'Pricing changed sharply as well. Evernote retired the old $129.99 Personal plan in favor of stricter tiers: Free stops at 50 notes, 1 notebook, and 1 device; Starter costs $99/yr ($14.99/mo) and caps you at 1,000 notes, 20 notebooks, 3 devices, and 5 GB; lifting those ceilings for unlimited notes, offline notebooks, PDF annotations, and full AI features now requires Advanced at $249.99/yr ($24.99/mo). Paired with frequent in-app upgrade prompts and private-equity ownership focused on raising revenue per user, many people are rethinking whether a decade of notes belongs behind a $250/yr gate.',
				],
				figure: {
					src: '/blog/apps/evernote.webp',
					alt: 'Evernote desktop interface showing the left sidebar with Notes, Tasks, Files, and Calendar, a Travel notebook list in the middle, and a rich Barcelona itinerary note with AI Edit in the editor',
					caption:
						'Evernote v11 on desktop with the Notes, Tasks, and Calendar sidebar, a Travel notebook list, and its rich note editor with AI Edit.',
					width: 1764,
					height: 884,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading: 'Plain Markdown files in one folder instead of .enex archives',
				paragraphs: [
					'Noura stores notes, tasks, project briefs, calendar records, meeting transcripts, and AI conversations as ordinary .md files inside a single folder on your drive. You never trigger an export job or unpack XML to read your writing outside the app.',
					'Because the folder on disk is canonical, VS Code, Neovim, Git, rsync, and local coding agents can read and edit workspace files directly without waiting on a vendor API. Unchanged notes stay byte-for-byte identical when opened and closed, and stable object IDs survive file moves and renames in Noura or your OS file manager.',
					'Noura keeps a SQLite search index strictly outside your workspace folder as a disposable cache. Delete every index.sqlite file on disk and Noura rebuilds the exact same state from your plain Markdown files.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every note, task, project brief, calendar entry, and transcript in Noura lives as an ordinary Markdown file on your drive.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-and-offline-transcription',
				heading:
					'Built-in Tasks, Projects, Calendar, and offline transcription',
				paragraphs: [
					'Evernote includes Tasks, Calendar integration, and cloud AI Transcribe, though all three live inside a closed application you cannot extend with local plugins. Audio transcription in Evernote also sends recordings to cloud servers and puts full AI access behind the Advanced tier.',
					'Noura uses a small native Rust core (built with egui via eframe) that owns local files, search, the WYSIWYG Markdown editor, and the local speech kernel. Every workflow beyond notes runs as an optional, replaceable WebAssembly plugin inside Wasmtime on the same capability boundary available to third-party Rust and TypeScript plugins. Switch on only what each folder needs in Settings > Plugins:',
				],
				bullets: [
					'Tasks provides Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links back to workspace notes.',
					'Projects organizes multi-step work across Board, List, and Files views backed by the same Markdown folder.',
					'Calendar renders month, week, and day grids alongside your dated tasks without separate calendar glue.',
					'Dictation and Meeting Transcription record microphone or system audio locally offline and save clean Markdown transcripts straight into your folder with zero cloud upload.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura native Tasks plugin showing Today, Next 7 days, All, and My lists views inside the Rust desktop app',
					caption:
						'Noura Tasks runs as a first-party WebAssembly plugin with native desktop views backed by plain Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-evernote-ai',
				heading: 'Long-running Orbs agents vs. cloud AI Search and AI Edit',
				paragraphs: [
					'Evernote’s AI tools focus on cloud search, text rewrites inside the editor, and hosted audio transcription. They work only when you are online, send note data through vendor-controlled cloud pipelines, and wait for you to click a prompt inside a note.',
					'In 2026, day-to-day AI work has moved past one-off text rewrites toward persistent agents that hold memory and run on schedules or triggers. Right now people usually end up choosing between two awkward setups: babysitting a DIY local daemon like OpenClaw on their own machine, or handing files and credentials to hosted cloud VMs like Claude Duet, Grok Bot, Meta Muse, and Manus. When Manus had to wipe months of user data during its 2026 Meta acquisition unwind, it showed what happens when agent memory and working files sit on a vendor virtual machine.',
					'Noura builds persistent agents directly into your Markdown folder through Orbs. Each Orb is a plain Markdown file with instructions, writes its long-term memory as Markdown beside your notes, and runs on demand, on a schedule, or when a workspace event fires (such as right after a meeting transcript finishes).',
					'Safety boundaries live in the Rust runtime instead of relying on a prompt to behave. Every Orb runs under signed per-device Grants that restrict which folders, tools, and network hosts it can touch. Whenever an Orb reads untrusted input from the web, a shared edit, or a tool response, Noura enforces the Rule of Two and pauses outbound calls before local workspace text can leave your computer. Orbs work with BYOK API keys, ChatGPT Plus/Pro sign-in, or local Ollama models, and external agents can connect through local noura mcp or edit the folder directly.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura Orbs run scheduled and event-driven routines directly on your Markdown folder, keeping persistent memory in plain files under signed Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-pricing-and-platforms',
				heading: 'Encryption, 2026 pricing, and Linux support',
				paragraphs: [
					'Evernote protects data in transit and at rest on its cloud servers, yet its client-side encryption stops at highlighting a block of plain text inside a note and locking it with a passphrase. Full notebooks, titles, tags, images, and PDF attachments are not end-to-end encrypted. Noura encrypts all synced workspace bytes on your device before upload so the sync server sees only ciphertext. Both Noura’s desktop app and its official sync server are MIT open source, letting you self-host encrypted sync on SQLite or PostgreSQL at zero license cost.',
					'The price gap over three years is hard to ignore. Evernote Free caps you at 50 notes, 1 notebook, and 1 device. Evernote Starter costs $99/yr ($14.99/mo) and still stops at 1,000 notes, 20 notebooks, 3 devices, and 5 GB. Anyone with a real archive or multi-device workflow is pushed to Evernote Advanced at $249.99/yr ($24.99/mo) for unlimited notes, 20 GB+, offline notebooks, PDF annotations, and full AI.',
					'Noura’s native Rust desktop app is free, MIT open source, and unlimited offline with no note cap, no notebook cap, and no account required. Hosted end-to-end encrypted sync starts with a Free tier ($0, 100 MB, 1 workspace, up to 4 members), followed by Standard ($4/mo billed yearly or $5 monthly, 1 GB, up to 20 members) and Plus ($8/mo yearly or $10 monthly, 10 GB, 10 workspaces, up to 20 members), alongside free MIT self-hosting.',
					'Platform coverage cuts both ways today. Evernote runs on macOS, Windows, iOS, Android, and Web, with no official Linux desktop app. Noura runs natively on macOS, Windows, and Linux right now, while iOS and Android apps are still ahead on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. Evernote',
				paragraphs: [
					'Evernote is built around web clipping, scanned archives, and mobile access inside a managed cloud subscription. Noura puts your notes, tasks, and agents in plain Markdown files with zero-knowledge sync and native desktop builds on macOS, Windows, and Linux.',
				],
				table: {
					headers: ['Capability', 'Noura', 'Evernote'],
					rows: [
						[
							'License & source',
							'MIT open source (desktop app and sync server)',
							'Closed source, proprietary SaaS (owned by Bending Spoons)',
						],
						[
							'Storage & export format',
							'Plain Markdown (.md) files in one folder; disposable external SQLite cache',
							'Proprietary cloud DB; no native Markdown export (.enex XML, HTML, PDF only)',
						],
						[
							'External editors & Git',
							'Direct live editing and clean Git diffs; unchanged notes stay byte-for-byte identical',
							'No live file access; migrating to Markdown requires third-party .enex converters',
						],
						[
							'Encryption & sync',
							'Full zero-knowledge E2EE hosted sync or MIT self-hosted server (SQLite/PostgreSQL)',
							'Partial E2EE (passphrase on selected text blocks only); full notebooks and attachments are not E2EE',
						],
						[
							'2026 pricing',
							'Free unlimited desktop; hosted E2EE $0 Free (100 MB), $4/mo yr Standard, $8/mo yr Plus; $0 self-host',
							'Free $0 (50 notes, 1 notebook, 1 device); Starter $99/yr ($14.99/mo, 1,000 notes, 20 notebooks, 3 devices, 5 GB); Advanced $249.99/yr ($24.99/mo)',
						],
						[
							'Web Clipper & OCR',
							'No official browser clipper or handwriting OCR yet',
							'Strong Web Clipper plus OCR across images, PDFs, and handwriting',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in Wasm plugins: Tasks (Today, Next 7 days, All, My lists), Projects (Board, List, Files), Calendar',
							'Built-in Tasks and Google/Outlook Calendar integration; no Kanban project boards',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription into Markdown (zero cloud upload)',
							'Cloud AI Transcribe (requires internet; full AI locked to Advanced tier)',
						],
						[
							'Extensibility',
							'Sandboxed WebAssembly plugins (Rust or TypeScript SDK) toggled per folder',
							'No local plugin SDK; limited to cloud integrations and API',
						],
						[
							'AI & long-running agents',
							'AI chat, local noura mcp, and Orbs (Markdown memory, schedules/events, Grants, Rule of Two; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Cloud AI Search, AI Edit, and AI Transcribe inside vendor infrastructure',
						],
						[
							'Platforms',
							'Native macOS, Windows, and Linux (iOS & Android on roadmap)',
							'macOS, Windows, iOS, Android, Web; no official Linux desktop app',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which workspace fits how you work',
				paragraphs: [
					'Stay with Evernote if you rely every day on its Web Clipper, OCR search inside scanned PDFs and handwritten notes, mobile apps on iOS and Android right now, and you are comfortable paying $249.99/yr for unlimited notes inside a closed cloud service.',
					'Choose Noura if you want plain Markdown files on disk with zero note limits, full end-to-end encryption with optional MIT self-hosting, a native macOS, Windows, and Linux desktop app free of upsell banners, offline dictation and meeting transcription, sandboxed WebAssembly plugins, and persistent Orbs agents that run on your own folder.',
					'To try Noura with your Evernote archive, export one notebook from Evernote as an .enex file, convert it to Markdown with an open-source converter such as Yarle, open the resulting folder directly in Noura, and toggle on Tasks, Projects, Calendar, Transcription, or AI in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'Evernote v11 improved sync stability and keeps strong Web Clipper and OCR tools, yet locks notes in a proprietary cloud DB with no native Markdown export and charges $249.99/yr for unlimited notes.',
			'Noura is MIT open source on macOS, Windows, and Linux with unlimited local Markdown files, zero-knowledge E2EE sync starting at $0 (or free self-hosting), offline transcription, and sandboxed WebAssembly plugins.',
			'Instead of cloud-only AI rewrites or hosted VM agents, Noura Orbs run on schedules and workspace events directly over your Markdown folder under signed Grants and Rule of Two checks.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Joplin',
				href: '/blog/noura-vs-joplin/',
			},
			{
				label: 'Noura vs. Obsidian',
				href: '/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Notion',
				href: '/blog/noura-vs-notion/',
			},
			{
				label: 'Best Joplin alternatives',
				href: '/blog/best-joplin-alternatives/',
			},
		],
		faqs: [
			{
				question: 'Can Evernote export directly to Markdown files?',
				answer:
					'No. Evernote exports notes as .enex XML archives, HTML, or PDF, with no native Markdown export. To move Evernote notes into Noura, export your notebooks as .enex, convert them to .md files using an open-source converter like Yarle, and open that folder directly in Noura.',
			},
			{
				question: 'How much does Evernote cost in 2026 compared to Noura?',
				answer:
					'Evernote Free limits you to 50 notes, 1 notebook, and 1 device. Evernote Starter costs $99/yr ($14.99/mo) with a 1,000-note cap, and Evernote Advanced costs $249.99/yr ($24.99/mo) for unlimited notes, offline notebooks, and full AI. Noura’s MIT desktop app is free and unlimited offline, hosted E2EE sync starts at $0 (100 MB) up to $4/mo yearly Standard and $8/mo yearly Plus, and self-hosting costs $0.',
			},
			{
				question: 'Does Evernote offer full end-to-end encryption like Noura?',
				answer:
					'No. Evernote only lets you encrypt selected blocks of plain text inside a note with a passphrase, leaving full notebooks, metadata, images, and PDF attachments without end-to-end encryption. Noura encrypts all synced workspace bytes on your device before upload on both hosted plans and the MIT self-hosted sync server.',
			},
			{
				question: 'Does Evernote have an official Linux desktop app in 2026?',
				answer:
					'No. Evernote supports macOS, Windows, iOS, Android, and Web, with no official native Linux client. Noura ships a native Rust desktop app for Linux alongside macOS and Windows today, while iOS and Android apps are on the roadmap.',
			},
			{
				question: 'How do Noura Orbs differ from Evernote AI Search and AI Edit?',
				answer:
					'Evernote’s AI features run on vendor cloud servers when you invoke them inside a note and require the $249.99/yr Advanced plan for full access. Noura Orbs are persistent agents defined in Markdown that run on schedules or workspace events, save memory in plain Markdown inside your folder, work with BYOK keys, ChatGPT Plus/Pro sign-in, or local Ollama models, and enforce signed Grants plus Rule of Two outbound checks in Rust.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-evernote',
		title:
			'Noura vs Evernote : fichiers Markdown, synchro E2EE et Orbs sans abonnement à 250 $/an',
		metaTitle: 'Noura vs Evernote : Markdown, E2EE et Orbs | Noura',
		description:
			'Comparez Noura et Evernote v11 : fichiers Markdown contre exports .enex, tarifs 2026 Starter et Advanced, synchro E2EE, Linux, transcription locale et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Sous Bending Spoons, Evernote v11 a corrigé une bonne partie de ses anciens problèmes de synchronisation et conserve un Web Clipper redoutable ainsi qu’une reconnaissance OCR sur PDF, photos et écriture manuscrite. Ces progrès s’accompagnent toutefois d’un forfait gratuit limité à 50 notes, d’un forfait Starter à 99 $/an plafonné à 1 000 notes et d’un forfait Advanced à 249,99 $/an. Noura prend une autre direction : des fichiers Markdown dans un seul dossier sur disque, une application Rust sous licence MIT, une synchronisation chiffrée de bout en bout, la transcription hors ligne et des agents locaux nommés Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-evernote.webp',
			alt: 'Visuel comparatif Noura et Evernote présentant les icônes des deux applications côte à côte',
			caption:
				'Evernote conserve vos carnets dans une base cloud propriétaire à paliers payants. Noura range notes, tâches, projets, calendrier, transcriptions et mémoire d’agents en fichiers Markdown dans un seul dossier.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'evernote-v11-strengths-and-lock-in',
				heading: 'Ce qu’Evernote v11 réussit, et où se ferment les murs',
				paragraphs: [
					'Evernote mérite un examen honnête en 2026. Depuis la reprise par Bending Spoons, l’architecture v11 a stabilisé la synchronisation en temps réel et réduit les doublons de notes qui agaçaient les habitués il y a quelques années. Son Web Clipper reste l’un des outils les plus rapides pour archiver proprement des pages web, et son moteur OCR indexe avec fiabilité le texte des reçus numérisés, des PDF, des photos et des notes manuscrites. Evernote intègre aussi des tâches, la liaison bidirectionnelle avec Google Agenda et Outlook, AI Search et la transcription cloud AI Transcribe.',
					'Les limites apparaissent dès qu’on regarde la propriété des fichiers et les tarifs. Chaque note repose dans la base cloud propriétaire d’Evernote, sans export natif en Markdown. Quitter Evernote oblige à exporter des archives XML .enex, du HTML ou des PDF puis à passer par un convertisseur tiers pour retrouver des fichiers .md exploitables. Sur ordinateur, Linux ne dispose toujours d’aucune application officielle, ce qui cantonne ses utilisateurs à l’interface web ou à une PWA.',
					'La grille tarifaire a aussi fortement durci. L’ancien forfait Personal à 129,99 $/an a disparu au profit de paliers plus serrés : le forfait Gratuit s’arrête à 50 notes, 1 carnet et 1 appareil ; Starter coûte 99 $/an (14,99 $/mois) tout en plafonnant l’usage à 1 000 notes, 20 carnets, 3 appareils et 5 Go ; lever ces limites pour obtenir des notes illimitées, les carnets hors ligne, l’annotation PDF et l’ensemble des fonctions IA impose désormais Advanced à 249,99 $/an (24,99 $/mois). Avec des incitations fréquentes à passer au forfait supérieur dans l’interface et une logique de monétisation typique du capital-investissement, beaucoup se demandent s’il est raisonnable de laisser dix ans de notes derrière une barrière à 250 $/an.',
				],
				figure: {
					src: '/blog/apps/evernote.webp',
					alt: 'Interface de bureau Evernote affichant la barre latérale Notes, Tasks, Files et Calendar, la liste du carnet Travel au centre et une note itinéraire de Barcelone avec AI Edit',
					caption:
						'Evernote v11 sur ordinateur avec sa barre latérale Notes, Tasks et Calendar, le carnet Travel et son éditeur enrichi doté d’AI Edit.',
					width: 1764,
					height: 884,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading: 'Des fichiers Markdown ordinaires plutôt que des archives .enex',
				paragraphs: [
					'Noura enregistre vos notes, tâches, fiches de projet, événements de calendrier, transcriptions de réunions et conversations IA sous forme de fichiers .md ordinaires dans un seul dossier sur votre disque. Aucune procédure d’export ni conversion XML n’est requise pour lire vos écrits hors de l’application.',
					'Comme le dossier sur disque fait foi, VS Code, Neovim, Git, rsync et vos agents de code locaux lisent et modifient vos fichiers directement, sans passer par une API hébergée. Les notes inchangées restent identiques octet pour octet à l’ouverture et à la fermeture, et des identifiants stables survivent aux déplacements et renommages dans Noura ou dans votre gestionnaire de fichiers.',
					'Noura utilise un index SQLite pour la recherche plein texte, strictement en dehors du dossier de travail comme simple cache jetable. Supprimez chaque fichier index.sqlite sur votre disque et Noura reconstruit exactement le même état à partir de vos fichiers Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque note, tâche, fiche de projet, entrée de calendrier et transcription dans Noura correspond à un fichier Markdown ordinaire sur votre disque.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-and-offline-transcription',
				heading:
					'Tâches, Projets, Calendrier intégrés et transcription hors ligne',
				paragraphs: [
					'Evernote rassemble déjà tâches, calendrier et AI Transcribe, mais dans un logiciel fermé impossible à étendre par des modules locaux. La transcription audio d’Evernote envoie également vos enregistrements vers des serveurs distants et réserve l’accès complet à l’IA au forfait Advanced.',
					'Noura s’appuie sur un noyau Rust natif léger (construit avec egui via eframe) qui gère les fichiers locaux, la recherche, l’éditeur Markdown visuel et le moteur vocal local. Chaque module au-delà des notes est une extension WebAssembly optionnelle et remplaçable dans Wasmtime, soumise à la même frontière de permissions que les extensions tierces écrites en Rust ou en TypeScript. Activez uniquement ce qui sert dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Tâches offre les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Toutes (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets organise les chantiers plus longs en vues Tableau (Board), Liste (List) et Fichiers (Files) adossées au même dossier Markdown.',
					'Calendrier affiche les grilles mois, semaine et jour avec vos tâches datées sans bricolage externe.',
					'Dictée et Transcription de réunions enregistrent le micro ou l’audio système hors ligne sur votre ordinateur et écrivent directement une note Markdown propre dans votre dossier, sans envoi vers un nuage.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Extension native Tâches de Noura affichant les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes dans l’application Rust',
					caption:
						'Noura Tâches fonctionne comme une extension WebAssembly intégrée avec une interface native adossée à des fichiers Markdown.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-evernote-ai',
				heading: 'Des agents durables (Orbs) face à AI Search et AI Edit dans le nuage',
				paragraphs: [
					'Les outils IA d’Evernote portent sur la recherche en ligne, la réécriture dans l’éditeur et la transcription hébergée. Ils exigent une connexion internet, font transiter vos notes par les serveurs du fournisseur et attendent que vous lanciez chaque action à la main dans une note.',
					'En 2026, le travail quotidien avec l’IA dépasse la simple retouche de texte pour aller vers des agents persistants dotés d’une mémoire, capables de tourner selon un horaire ou un événement. Beaucoup hésitent aujourd’hui entre deux compromis pesants : entretenir un démon local bricolé comme OpenClaw sur leur machine, ou confier fichiers et accès à des machines virtuelles hébergées comme Claude Duet, Grok Bot, Meta Muse ou Manus. En 2026, l’effacement de mois de données utilisateurs chez Manus lors du dénouement de son rachat par Meta a montré ce qu’on risque en laissant sa mémoire d’agent sur la VM d’un fournisseur.',
					'Noura intègre des agents persistants directement dans votre dossier Markdown avec les Orbs. Chaque Orb est un fichier Markdown ordinaire contenant ses consignes, conserve sa mémoire à long terme en Markdown à côté de vos notes et s’exécute à la demande, selon un calendrier ou sur un événement du dossier (par exemple dès qu’une transcription de réunion se termine).',
					'Les contrôles de sécurité vivent dans le noyau Rust plutôt que dans une consigne de prompt. Chaque Orb fonctionne avec des autorisations signées par appareil (Grants) qui limitent les dossiers, les outils et les hôtes réseau accessibles. Dès qu’un Orb lit une entrée externe non fiable (page web, édition partagée ou retour d’outil), Noura applique la règle de deux (Rule of Two) et suspend les appels sortants avant qu’un texte du dossier ne quitte l’ordinateur. Les Orbs acceptent vos clés API (BYOK), une connexion ChatGPT Plus/Pro ou des modèles locaux Ollama, et des agents externes peuvent aussi se connecter en local via noura mcp ou éditer directement le dossier.',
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
				id: 'encryption-pricing-and-platforms',
				heading: 'Chiffrement, tarifs 2026 et prise en charge de Linux',
				paragraphs: [
					'Evernote protège les échanges en transit et les serveurs au repos, mais son chiffrement côté client se limite à sélectionner un bloc de texte brut dans une note pour le verrouiller par phrase de passe. Les carnets entiers, titres, étiquettes, images et pièces jointes PDF ne bénéficient pas du chiffrement de bout en bout. Noura chiffre chaque octet synchronisé sur votre appareil avant l’envoi, afin que le serveur ne reçoive que des données chiffrées. L’application de bureau et le serveur officiel sont tous deux publiés sous licence MIT, ce qui permet d’auto-héberger la synchronisation chiffrée sur SQLite ou PostgreSQL gratuitement.',
					'Sur trois ans, l’écart de prix pèse lourd. Evernote Gratuit s’arrête à 50 notes, 1 carnet et 1 appareil. Evernote Starter coûte 99 $/an (14,99 $/mois) avec un plafond de 1 000 notes, 20 carnets, 3 appareils et 5 Go. Dès que votre archive grossit ou que vous travaillez sur plusieurs appareils, il faut passer à Evernote Advanced à 249,99 $/an (24,99 $/mois) pour les notes illimitées, 20 Go et plus, les carnets hors ligne, l’annotation PDF et l’IA complète.',
					'L’application de bureau Rust de Noura est gratuite, libre sous licence MIT et illimitée hors ligne, sans plafond de notes, sans limite de carnets et sans compte requis. La synchronisation chiffrée hébergée commence par un forfait Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres), suivi de Standard (4 $/mois en annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres), en plus de l’auto-hébergement MIT gratuit.',
					'Côté plateformes, chaque outil a son avantage actuel. Evernote fonctionne sur macOS, Windows, iOS, Android et le Web, sans application de bureau Linux officielle. Noura tourne nativement sur macOS, Windows et Linux dès maintenant, tandis que les applications iOS et Android suivent sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs Evernote',
				paragraphs: [
					'Evernote mise sur la capture web, les archives numérisées et l’accès mobile dans un abonnement cloud géré. Noura réunit vos notes, vos tâches et vos agents en fichiers Markdown ordinaires avec synchronisation zéro-connaissance et application Rust native sur macOS, Windows et Linux.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Evernote'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT libre (application de bureau et serveur de synchro)',
							'Code fermé, service SaaS propriétaire (détenu par Bending Spoons)',
						],
						[
							'Format de stockage et d’export',
							'Fichiers Markdown (.md) dans un dossier ; cache SQLite externe jetable',
							'Base cloud propriétaire ; aucun export Markdown natif (.enex XML, HTML, PDF uniquement)',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe et diffs Git propres ; notes inchangées identiques octet pour octet',
							'Aucun accès direct aux fichiers ; convertir vers Markdown exige un outil .enex tiers',
						],
						[
							'Chiffrement et synchro',
							'Synchro E2EE complète hébergée ou serveur MIT auto-hébergé (SQLite/PostgreSQL)',
							'Chiffrement partiel (blocs de texte sélectionnés par phrase de passe ; carnets et pièces jointes hors E2EE)',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité ; E2EE hébergée dès 0 $ (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus ; 0 $ auto-hébergé',
							'Gratuit 0 $ (50 notes, 1 carnet, 1 appareil) ; Starter 99 $/an (14,99 $/mois, 1 000 notes, 20 carnets, 3 appareils, 5 Go) ; Advanced 249,99 $/an (24,99 $/mois)',
						],
						[
							'Web Clipper et OCR',
							'Pas encore d’extension navigateur officielle ni d’OCR manuscrit',
							'Web Clipper de référence et OCR sur images, PDF et écriture manuscrite',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm natives : Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes), Projets (Tableau, Liste, Fichiers), Calendrier',
							'Tâches intégrées et synchro Google Agenda / Outlook ; pas de tableaux Kanban',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées vers Markdown (zéro envoi cloud)',
							'AI Transcribe dans le nuage (connexion requise ; IA complète sur Advanced)',
						],
						[
							'Extensibilité',
							'Extensions WebAssembly isolées (SDK Rust ou TypeScript) activables par dossier',
							'Aucun SDK d’extensions locales ; limité aux intégrations cloud et à l’API',
						],
						[
							'IA et agents durables',
							'Chat IA, noura mcp local et Orbs (mémoire Markdown, horaires/événements, Grants, règle de deux ; BYOK, ChatGPT Plus/Pro, Ollama)',
							'AI Search, AI Edit et AI Transcribe sur l’infrastructure cloud du fournisseur',
						],
						[
							'Plateformes',
							'macOS, Windows et Linux natifs (iOS et Android sur la feuille de route)',
							'macOS, Windows, iOS, Android, Web ; aucune application Linux officielle',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon de travailler',
				paragraphs: [
					'Gardez Evernote si vous dépendez chaque jour de son Web Clipper, de la recherche OCR dans vos PDF numérisés et notes manuscrites, de ses applications mobiles iOS et Android dès aujourd’hui, et que payer 249,99 $/an pour des notes illimitées dans un service fermé vous convient.',
					'Choisissez Noura si vous voulez des fichiers Markdown ordinaires sur disque sans plafond de notes, un chiffrement de bout en bout complet avec auto-hébergement MIT possible, une application native macOS, Windows et Linux sans bannières incitatives, la dictée et la transcription de réunions hors ligne, des extensions WebAssembly isolées et des agents Orbs qui travaillent sur votre dossier.',
					'Pour tester Noura à partir de vos archives Evernote, exportez un carnet Evernote au format .enex, convertissez-le en Markdown avec un outil libre comme Yarle, ouvrez le dossier obtenu directement dans Noura puis activez Tâches, Projets, Calendrier, Transcription ou IA dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'Evernote v11 a fiabilisé la synchronisation et garde d’excellents outils Web Clipper et OCR, mais enferme vos notes dans une base cloud propriétaire sans export Markdown natif et facture 249,99 $/an pour lever le plafond de notes.',
			'Noura est libre sous licence MIT sur macOS, Windows et Linux avec des fichiers Markdown illimités, une synchro E2EE dès 0 $ (ou auto-hébergement gratuit), la transcription hors ligne et des extensions WebAssembly isolées.',
			'Au lieu d’une IA uniquement cloud ou d’agents sur VM hébergée, les Orbs de Noura tournent sur horaires et événements directement sur votre dossier Markdown avec Grants signés et règle de deux.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Joplin',
				href: '/fr/blog/noura-vs-joplin/',
			},
			{
				label: 'Noura vs Obsidian',
				href: '/fr/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs Notion',
				href: '/fr/blog/noura-vs-notion/',
			},
			{
				label: 'Meilleures alternatives à Joplin',
				href: '/fr/blog/best-joplin-alternatives/',
			},
		],
		faqs: [
			{
				question: 'Evernote peut-il exporter directement en fichiers Markdown ?',
				answer:
					'Non. Evernote exporte les notes en archives XML .enex, en HTML ou en PDF, sans export Markdown natif. Pour transférer vos notes vers Noura, exportez vos carnets en .enex, convertissez-les en fichiers .md avec un convertisseur libre comme Yarle, puis ouvrez ce dossier directement dans Noura.',
			},
			{
				question: 'Combien coûte Evernote en 2026 par rapport à Noura ?',
				answer:
					'Evernote Gratuit limite l’usage à 50 notes, 1 carnet et 1 appareil. Evernote Starter coûte 99 $/an (14,99 $/mois) avec un plafond de 1 000 notes, et Evernote Advanced coûte 249,99 $/an (24,99 $/mois) pour des notes illimitées, les carnets hors ligne et l’IA complète. L’application de bureau MIT de Noura est gratuite et illimitée hors ligne ; la synchro E2EE hébergée démarre à 0 $ (100 Mo), puis 4 $/mois en annuel (Standard) et 8 $/mois en annuel (Plus), et l’auto-hébergement coûte 0 $.',
			},
			{
				question:
					'Evernote propose-t-il un chiffrement de bout en bout complet comme Noura ?',
				answer:
					'Non. Evernote permet seulement de chiffrer des blocs de texte sélectionnés dans une note avec une phrase de passe, laissant les carnets complets, les métadonnées, les images et les pièces jointes PDF hors E2EE. Noura chiffre tous les octets synchronisés sur votre appareil avant l’envoi, tant sur ses forfaits hébergés que sur son serveur auto-hébergé sous licence MIT.',
			},
			{
				question:
					'Existe-t-il une application Linux officielle pour Evernote en 2026 ?',
				answer:
					'Non. Evernote couvre macOS, Windows, iOS, Android et le Web, sans client de bureau Linux officiel. Noura propose dès aujourd’hui une application native en Rust pour Linux aux côtés de macOS et Windows, tandis que les versions iOS et Android figurent sur la feuille de route.',
			},
			{
				question:
					'Comment les Orbs de Noura se distinguent-ils d’AI Search et AI Edit dans Evernote ?',
				answer:
					'Les fonctions IA d’Evernote s’exécutent sur les serveurs cloud du fournisseur à chaque sollicitation dans une note et demandent le forfait Advanced à 249,99 $/an pour un accès complet. Les Orbs de Noura sont des agents persistants définis en Markdown qui tournent sur horaires ou événements du dossier, enregistrent leur mémoire en Markdown dans votre dossier, fonctionnent avec vos clés BYOK, ChatGPT Plus/Pro ou Ollama local, et appliquent des Grants signés ainsi que la règle de deux dans le noyau Rust.',
			},
		],
	},
	es: {
		slug: 'noura-vs-evernote',
		title:
			'Noura vs. Evernote: archivos Markdown, cifrado E2EE y Orbs sin pagar $250/año',
		metaTitle: 'Noura vs. Evernote: Markdown, E2EE y Orbs | Noura',
		description:
			'Compara Noura y Evernote v11: Markdown simple frente a archivos .enex, precios 2026 Starter y Advanced, cifrado E2EE, soporte en Linux, transcripción local y Orbs.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Bajo Bending Spoons, Evernote v11 corrigió buena parte de sus antiguos fallos de sincronización y mantiene un excelente recortador web junto con OCR en PDF, fotos y escritura a mano. Esas mejoras llegaron con un tope gratuito de 50 notas, un plan Starter de $99/año limitado a 1000 notas y un plan Advanced de $249.99/año. Noura toma otro camino: archivos Markdown simples en una carpeta en disco, una app de escritorio nativa en Rust bajo licencia MIT, sincronización cifrada de extremo a extremo, transcripción sin conexión y agentes locales Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-evernote.webp',
			alt: 'Gráfico comparativo de Noura y Evernote mostrando los iconos de ambas aplicaciones lado a lado',
			caption:
				'Evernote guarda tus libretas en una base de datos propietaria en la nube sujeta a planes escalonados. Noura guarda notas, tareas, proyectos, calendario, transcripciones y memoria de agentes como archivos Markdown simples en una carpeta.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'evernote-v11-strengths-and-lock-in',
				heading:
					'Qué hace bien Evernote v11 y dónde están sus límites',
				paragraphs: [
					'Evernote merece una evaluación justa en 2026. Con Bending Spoons, la arquitectura v11 estabilizó la sincronización en tiempo real y redujo los errores de notas duplicadas que frustraron a usuarios veteranos hace unos años. Su Web Clipper sigue siendo una de las formas más rápidas de guardar páginas web limpias en una libreta, y su OCR indexa con fiabilidad el texto dentro de recibos escaneados, PDF, fotos y páginas escritas a mano. Evernote también incluye Tareas, integración bidireccional con Google Calendar y Outlook, AI Search y transcripción en la nube con AI Transcribe.',
					'Los problemas aparecen en la propiedad de los archivos y en el precio. Cada nota vive en la base en la nube propietaria de Evernote y sigue sin existir exportación nativa a Markdown. Salir de Evernote implica exportar archivos XML .enex, HTML o PDF y pasar por un conversor de terceros para recuperar archivos Markdown útiles. En escritorio, Linux sigue sin aplicación nativa oficial, dejando a sus usuarios en el cliente web o una PWA.',
					'Las tarifas también cambiaron con fuerza. Evernote retiró el antiguo plan Personal de $129.99/año y lo reemplazó por niveles más estrictos: Free se detiene en 50 notas, 1 libreta y 1 dispositivo; Starter cuesta $99/año ($14.99/mes) y te limita a 1000 notas, 20 libretas, 3 dispositivos y 5 GB; quitar esos topes para tener notas ilimitadas, libretas sin conexión, anotación de PDF y toda la IA exige ahora Advanced a $249.99/año ($24.99/mes). Si sumas los avisos frecuentes de suscripción dentro de la app y una gestión enfocada en elevar el ingreso por usuario, muchos se plantean si una década de notas debería quedar tras un muro de $250/año.',
				],
				figure: {
					src: '/blog/apps/evernote.webp',
					alt: 'Interfaz de escritorio de Evernote mostrando la barra lateral con Notes, Tasks, Files y Calendar, la lista de la libreta Travel al centro y una nota de itinerario de Barcelona con AI Edit',
					caption:
						'Evernote v11 en escritorio con la barra lateral de Notes, Tasks y Calendar, la libreta Travel y su editor enriquecido con AI Edit.',
					width: 1764,
					height: 884,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading:
					'Archivos Markdown simples en una carpeta en lugar de archivos .enex',
				paragraphs: [
					'Noura guarda notas, tareas, fichas de proyecto, registros de calendario, transcripciones de reuniones y conversaciones de IA como archivos .md normales dentro de una sola carpeta en tu disco. Nunca necesitas lanzar una exportación ni desempaquetar XML para leer tus textos fuera de la app.',
					'Como la carpeta en disco es la fuente oficial, VS Code, Neovim, Git, rsync y tus agentes de código locales leen y editan los archivos directamente sin esperar a la API de ningún proveedor. Las notas sin cambios quedan idénticas byte por byte al abrirse y cerrarse, y los identificadores estables sobreviven a movimientos y renombrados en Noura o en tu gestor de archivos.',
					'Noura mantiene un índice de búsqueda SQLite estrictamente fuera de tu carpeta de trabajo como caché desechable. Borra cada archivo index.sqlite del disco y Noura reconstruye exactamente el mismo estado desde tus archivos Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando carpetas Markdown simples junto a una nota abierta en el editor nativo en Rust',
					caption:
						'Cada nota, tarea, ficha de proyecto, evento de calendario y transcripción en Noura vive como un archivo Markdown normal en tu disco.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-and-offline-transcription',
				heading:
					'Tareas, Proyectos, Calendario y transcripción sin conexión integrados',
				paragraphs: [
					'Evernote incluye Tareas, integración con calendario y AI Transcribe en la nube, aunque los tres viven dentro de una aplicación cerrada que no puedes extender con plugins locales. Además, la transcripción de audio de Evernote envía las grabaciones a servidores en la nube y reserva el acceso completo a la IA para el plan Advanced.',
					'Noura parte de un núcleo nativo ligero en Rust (construido con egui sobre eframe) que gestiona archivos locales, búsqueda, el editor Markdown WYSIWYG y el motor de voz local. Cada flujo adicional corre como un plugin WebAssembly opcional y reemplazable dentro de Wasmtime, en la misma frontera de capacidades abierta a plugins de terceros en Rust y TypeScript. Activa solo lo que cada carpeta necesite en Ajustes > Complementos:',
				],
				bullets: [
					'Tareas incluye vistas de Hoy, Próximos 7 días, Todas y Mis listas con fechas límite, prioridades y enlaces directos a las notas del espacio.',
					'Proyectos organiza el trabajo en varias etapas mediante vistas de Tablero, Lista y Archivos sobre la misma carpeta Markdown.',
					'Calendario muestra vistas de mes, semana y día junto a tus tareas con fecha, sin conectores externos.',
					'Dictado y Transcripción de reuniones graban el micrófono o el audio del sistema localmente sin conexión y guardan transcripciones Markdown limpias directo en tu carpeta, sin subir audio a la nube.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Plugin nativo de Tareas en Noura mostrando las vistas Hoy, Próximos 7 días, Todas y Mis listas dentro de la app de escritorio en Rust',
					caption:
						'Tareas de Noura corre como plugin WebAssembly oficial con vistas nativas de escritorio respaldadas por archivos Markdown simples.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-evernote-ai',
				heading:
					'Agentes persistentes Orbs frente a AI Search y AI Edit en la nube',
				paragraphs: [
					'Las herramientas de IA de Evernote se centran en búsqueda en la nube, reescrituras dentro del editor y transcripción alojada. Solo funcionan con conexión a internet, pasan tus notas por servidores del proveedor y esperan a que pulses un botón dentro de una nota.',
					'En 2026, el trabajo diario con IA ha superado las reescrituras puntuales para apoyarse en agentes persistentes que conservan memoria y se ejecutan según horarios o eventos. Hoy la gente suele elegir entre dos caminos incómodos: vigilar un demonio local casero como OpenClaw en su equipo, o entregar archivos y credenciales a máquinas virtuales alojadas como Claude Duet, Grok Bot, Meta Muse y Manus. Cuando Manus tuvo que borrar meses de datos de usuarios durante el cierre de su compra por Meta en 2026, quedó claro qué pasa cuando la memoria y los archivos de un agente viven en la máquina virtual de un tercero.',
					'Noura integra agentes persistentes directamente en tu carpeta Markdown mediante los Orbs. Cada Orb es un archivo Markdown simple con instrucciones, escribe su memoria a largo plazo en Markdown junto a tus notas y corre bajo demanda, por horario o ante un evento del espacio de trabajo (por ejemplo, apenas termina una transcripción de reunión).',
					'Las barreras de seguridad viven en el entorno en Rust en vez de esperar que el prompt obedezca. Cada Orb corre bajo Grants firmados por dispositivo que limitan carpetas, herramientas y servidores de red permitidos. Cuando un Orb lee datos externos no confiables de la web, una edición compartida o la respuesta de una herramienta, Noura aplica la Regla de Dos y pausa las llamadas salientes antes de que el texto local salga de tu equipo. Los Orbs funcionan con claves API BYOK, inicio de sesión de ChatGPT Plus/Pro o modelos locales con Ollama, y los agentes externos pueden conectarse vía noura mcp local o editar la carpeta directamente.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat IA y Orbs de Noura trabajando directamente sobre archivos Markdown locales bajo permisos explícitos',
					caption:
						'Los Orbs de Noura ejecutan rutinas programadas y por eventos directamente sobre tu carpeta Markdown, conservando memoria persistente en archivos simples bajo Grants firmados y comprobaciones de la Regla de Dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-pricing-and-platforms',
				heading: 'Cifrado, precios de 2026 y soporte en Linux',
				paragraphs: [
					'Evernote protege los datos en tránsito y en reposo en sus servidores en la nube, pero su cifrado del lado del cliente se limita a seleccionar un bloque de texto plano dentro de una nota y bloquearlo con una frase de contraseña. Ni las libretas completas, ni los títulos, etiquetas, imágenes o adjuntos PDF llevan cifrado de extremo a extremo. Noura cifra todos los bytes sincronizados en tu dispositivo antes de subirlos para que el servidor solo vea texto cifrado. Tanto la app de escritorio como el servidor oficial de sincronización de Noura son de código abierto MIT, así que puedes autoalojar la sincronización cifrada en SQLite o PostgreSQL sin costo de licencia.',
					'La diferencia de precio a tres años es difícil de ignorar. Evernote Free te limita a 50 notas, 1 libreta y 1 dispositivo. Evernote Starter cuesta $99/año ($14.99/mes) y sigue poniéndote tope en 1000 notas, 20 libretas, 3 dispositivos y 5 GB. Quien tenga un archivo real o use varios dispositivos termina empujado a Evernote Advanced por $249.99/año ($24.99/mes) para obtener notas ilimitadas, 20 GB+, libretas sin conexión, anotación de PDF y toda la IA.',
					'La app de escritorio nativa en Rust de Noura es gratuita, MIT de código abierto e ilimitada sin conexión, sin tope de notas, sin tope de libretas y sin cuenta obligatoria. La sincronización alojada con cifrado E2EE arranca en un plan Gratis ($0, 100 MB, 1 espacio, hasta 4 miembros), seguido de Standard ($4/mes anual o $5 mensual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual o $10 mensual, 10 GB, 10 espacios, hasta 20 miembros), junto al autoalojamiento gratuito bajo licencia MIT.',
					'La cobertura de plataformas tiene matices en ambos sentidos. Evernote corre en macOS, Windows, iOS, Android y Web, sin aplicación de escritorio oficial para Linux. Noura corre hoy de forma nativa en macOS, Windows y Linux, mientras que las apps de iOS y Android siguen en la hoja de ruta.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa lado a lado: Noura vs. Evernote',
				paragraphs: [
					'Evernote está pensado para recortar páginas web, escanear archivos y consultar en el teléfono dentro de una suscripción en la nube. Noura pone tus notas, tareas y agentes en archivos Markdown simples con sincronización de conocimiento cero y versiones nativas para macOS, Windows y Linux.',
				],
				table: {
					headers: ['Capacidad', 'Noura', 'Evernote'],
					rows: [
						[
							'Licencia y código',
							'Código abierto MIT (app de escritorio y servidor de sincronización)',
							'Código cerrado, SaaS propietario (propiedad de Bending Spoons)',
						],
						[
							'Almacenamiento y exportación',
							'Archivos Markdown (.md) simples en una carpeta; caché SQLite externa desechable',
							'Base en la nube propietaria; sin exportación Markdown nativa (solo XML .enex, HTML y PDF)',
						],
						[
							'Editores externos y Git',
							'Edición directa en vivo y diffs limpios en Git; las notas sin cambios quedan idénticas byte por byte',
							'Sin acceso directo a archivos; migrar a Markdown requiere conversores .enex de terceros',
						],
						[
							'Cifrado y sincronización',
							'E2EE completo de conocimiento cero alojado o servidor autoalojado MIT (SQLite/PostgreSQL)',
							'E2EE parcial (solo bloques de texto seleccionados con contraseña); libretas y adjuntos sin E2EE',
						],
						[
							'Precios en 2026',
							'Escritorio gratis ilimitado; E2EE alojado $0 Gratis (100 MB), $4/mes anual Standard, $8/mes anual Plus; $0 autoalojado',
							'Free $0 (50 notas, 1 libreta, 1 dispositivo); Starter $99/año ($14.99/mes, 1000 notas, 20 libretas, 3 dispositivos, 5 GB); Advanced $249.99/año ($24.99/mes)',
						],
						[
							'Recortador web y OCR',
							'Sin recortador oficial de navegador ni OCR de escritura a mano todavía',
							'Potente Web Clipper más OCR sobre imágenes, PDF y escritura a mano',
						],
						[
							'Tareas, Proyectos y Calendario',
							'Plugins Wasm integrados: Tareas (Hoy, Próximos 7 días, Todas, Mis listas), Proyectos (Tablero, Lista, Archivos), Calendario',
							'Tareas integradas e integración con Google Calendar y Outlook; sin tableros Kanban de proyectos',
						],
						[
							'Voz y transcripción',
							'Dictado y Transcripción de reuniones sin conexión a Markdown (sin subir a la nube)',
							'AI Transcribe en la nube (requiere internet; IA completa bloqueada en plan Advanced)',
						],
						[
							'Extensibilidad',
							'Plugins WebAssembly aislados (SDK de Rust o TypeScript) activables por carpeta',
							'Sin SDK local de plugins; limitado a integraciones en la nube y API',
						],
						[
							'IA y agentes persistentes',
							'Chat IA, noura mcp local y Orbs (memoria Markdown, horarios/eventos, Grants, Regla de Dos; BYOK, ChatGPT Plus/Pro, Ollama)',
							'AI Search, AI Edit y AI Transcribe en la nube dentro de la infraestructura del proveedor',
						],
						[
							'Plataformas',
							'macOS, Windows y Linux nativos (iOS y Android en hoja de ruta)',
							'macOS, Windows, iOS, Android, Web; sin app de escritorio oficial para Linux',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Qué espacio encaja con tu forma de trabajar',
				paragraphs: [
					'Quédate con Evernote si dependes todos los días de su Web Clipper, de la búsqueda OCR en PDF escaneados y apuntes a mano, de sus apps para iOS y Android desde hoy, y te resulta razonable pagar $249.99/año por notas ilimitadas en un servicio cerrado en la nube.',
					'Elige Noura si prefieres archivos Markdown simples en disco sin tope de notas, cifrado de extremo a extremo completo con autoalojamiento MIT opcional, una app nativa para macOS, Windows y Linux libre de banners de suscripción, dictado y transcripción de reuniones sin conexión, plugins WebAssembly aislados y agentes Orbs persistentes trabajando sobre tu propia carpeta.',
					'Para probar Noura con tu archivo de Evernote, exporta una libreta de Evernote como archivo .enex, conviértela a Markdown con una herramienta abierta como Yarle, abre la carpeta resultante directo en Noura y activa Tareas, Proyectos, Calendario, Transcripción o IA en Ajustes > Complementos.',
				],
			},
		],
		takeaways: [
			'Evernote v11 mejoró la estabilidad de la sincronización y conserva buenas herramientas de Web Clipper y OCR, pero encierra las notas en una base propietaria sin exportación nativa a Markdown y cobra $249.99/año por notas ilimitadas.',
			'Noura es código abierto MIT en macOS, Windows y Linux con archivos Markdown locales ilimitados, sincronización E2EE de conocimiento cero desde $0 (o autoalojamiento gratuito), transcripción sin conexión y plugins WebAssembly aislados.',
			'En lugar de reescrituras de IA en la nube o agentes en máquinas virtuales ajenas, los Orbs de Noura corren por horario y eventos directamente sobre tu carpeta Markdown bajo Grants firmados y comprobaciones de la Regla de Dos.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Joplin',
				href: '/es/blog/noura-vs-joplin/',
			},
			{
				label: 'Noura vs. Obsidian',
				href: '/es/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Notion',
				href: '/es/blog/noura-vs-notion/',
			},
			{
				label: 'Mejores alternativas a Joplin',
				href: '/es/blog/best-joplin-alternatives/',
			},
		],
		faqs: [
			{
				question:
					'¿Puede Evernote exportar directamente a archivos Markdown?',
				answer:
					'No. Evernote exporta notas en archivos XML .enex, HTML o PDF, sin exportación nativa a Markdown. Para llevar tus notas de Evernote a Noura, exporta tus libretas como .enex, conviértelas a archivos .md con un conversor abierto como Yarle y abre esa carpeta directamente en Noura.',
			},
			{
				question:
					'¿Cuánto cuesta Evernote en 2026 comparado con Noura?',
				answer:
					'Evernote Free te limita a 50 notas, 1 libreta y 1 dispositivo. Evernote Starter cuesta $99/año ($14.99/mes) con un tope de 1000 notas, y Evernote Advanced cuesta $249.99/año ($24.99/mes) por notas ilimitadas, libretas sin conexión e IA completa. La app de escritorio MIT de Noura es gratuita e ilimitada sin conexión, la sincronización E2EE alojada va desde $0 (100 MB) hasta $4/mes anual en Standard y $8/mes anual en Plus, y el autoalojamiento cuesta $0.',
			},
			{
				question:
					'¿Ofrece Evernote cifrado de extremo a extremo completo como Noura?',
				answer:
					'No. Evernote solo permite cifrar con contraseña bloques seleccionados de texto plano dentro de una nota, dejando libretas completas, metadatos, imágenes y adjuntos PDF sin cifrado de extremo a extremo. Noura cifra todos los bytes sincronizados en tu dispositivo antes de subirlos tanto en planes alojados como en el servidor autoalojado MIT.',
			},
			{
				question:
					'¿Tiene Evernote una aplicación oficial de escritorio para Linux en 2026?',
				answer:
					'No. Evernote funciona en macOS, Windows, iOS, Android y Web, sin cliente nativo oficial para Linux. Noura ofrece hoy una aplicación de escritorio nativa en Rust para Linux junto a macOS y Windows, mientras las apps para iOS y Android siguen en la hoja de ruta.',
			},
			{
				question:
					'¿En qué se diferencian los Orbs de Noura de AI Search y AI Edit en Evernote?',
				answer:
					'Las funciones de IA de Evernote corren en servidores en la nube del proveedor cuando las invocas dentro de una nota y exigen el plan Advanced de $249.99/año para el acceso completo. Los Orbs de Noura son agentes persistentes definidos en Markdown que corren por horario o eventos del espacio, guardan memoria en Markdown dentro de tu carpeta, funcionan con claves BYOK, ChatGPT Plus/Pro o modelos locales Ollama y aplican Grants firmados y comprobaciones de salida de la Regla de Dos en Rust.',
			},
		],
	},
};
