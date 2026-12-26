import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-joplin',
		title:
			'Noura vs. Joplin: Readable Markdown Folders, Native Tasks, and Orbs',
		metaTitle: 'Noura vs. Joplin: Plain Markdown, Tasks & Orbs | Noura',
		description:
			'Compare Noura and Joplin on readable Markdown folders vs. SQLite UUID sync files, Rust UI, Tasks, Projects, offline transcription, and Orbs agents.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '8 min read',
		author: 'Noura Team',
		lead: 'Joplin has been a dependable open-source Evernote replacement for years, with mature mobile apps and free end-to-end encryption over cloud drives. Yet its sync folder holds opaque UUID blobs backed by an authoritative SQLite database. Noura keeps a real Markdown folder on disk and builds native Rust Tasks, Projects, Calendar, offline transcription, and Orbs agents on top.',
		heroVisual: {
			src: '/blog/noura-vs-joplin.webp',
			alt: 'Noura vs. Joplin comparison contrasting human-readable Markdown workspace folders with opaque UUID sync files',
			caption:
				'Noura works directly on ordinary human-named Markdown folders, whereas Joplin relies on a local SQLite database and UUID-named sync files.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'readable-folder-vs-uuid-blobs',
				heading: 'Real Markdown folders vs. SQLite and opaque UUID sync files',
				paragraphs: [
					'Joplin is open source (AGPL-3.0-or-later) and earns loyalty for good reasons: familiar notebooks and tags, reliable Markdown editing, a strong browser web clipper, and built-in end-to-end encryption over OneDrive, Dropbox, WebDAV, Nextcloud, S3, or Syncthing.',
					'Where many new users get surprised is how Joplin actually stores files. On your computer, Joplin treats its local SQLite database as authoritative. When you sync to a folder or cloud drive, Joplin writes flat files named after internal IDs like 1a2b3c4d9f8e7a6b5c4d3e2f1a0b9c8d.md with serialized metadata footers attached. Those files exist for Joplin’s sync protocol. Editing them directly in VS Code, Neovim, or a shell script breaks sync state or triggers conflicts.',
					'Noura stores every note, task, project brief, calendar entry, transcript, and AI chat as a normal human-named Markdown file inside folders you organize yourself. Open any file in another editor, diff the folder in Git, or copy it to an external drive without an export step. Unchanged notes stay byte-for-byte identical, stable object IDs survive moves and renames, and index.sqlite lives strictly outside the workspace as a disposable cache that Noura rebuilds from disk if deleted.',
				],
				diagram: {
					src: '/blog/diagrams/noura-vs-joplin-folder-en.webp',
					alt: 'Comparison of Joplin UUID-named sync files and raw metadata versus readable folder and Markdown filenames in Noura',
					caption: 'Joplin sync targets name files with opaque UUIDs and warn against direct edits. Noura uses human-readable folders and protects external edits with revision checks.',
					width: 1840,
					height: 860,
				},
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop app displaying readable Markdown folders next to an open note in the native Rust editor',
					caption:
						'Every note, task, and project brief in Noura lives as an ordinary Markdown file in folders you name and control.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'interface-and-rust-speed',
				heading: 'Native Rust speed and a cleaner desktop interface',
				paragraphs: [
					'Joplin’s desktop client runs on Electron with a utilitarian three-pane notebook layout modeled on classic Evernote. Adding community plugins for tabs, calendars, and Kanban boards works, though the interface feels dated and Chromium’s memory overhead climbs as your note library and plugin count grow.',
					'Noura is built natively in Rust with egui (via eframe) for macOS, Windows, and Linux. Startup stays fast, RAM usage stays low, and the layout stays calm and uncluttered. Features beyond files, search, and the Markdown editor ship as WebAssembly plugins that you toggle on or off per folder in Settings > Plugins, so each workspace shows only the tools you actually use there.',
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
				id: 'tasks-projects-calendar-voice',
				heading:
					'Structured Tasks, Projects, Calendar, and offline meeting transcription',
				paragraphs: [
					'Joplin includes to-dos, which behave as checkbox notes with an optional alarm date inside a notebook. That works for quick reminders, yet falls short when you manage weekly schedules or multi-step projects. Seeing a calendar grid requires third-party community plugins such as Agenda or Calendar Notes, and Joplin has no built-in offline dictation or meeting transcription.',
					'Noura ships first-party WebAssembly plugins for daily work out of the box, each storing durable data as plain Markdown inside your folder:',
				],
				bullets: [
					'Tasks provides dedicated Today, Next 7 days, All, and My lists views with due dates, priorities, and links back to your notes.',
					'Projects organizes larger efforts across Board, List, and Files views in the same workspace.',
					'Calendar displays month, week, and day grids alongside your dated tasks without community plugin glue.',
					'Dictation and Meeting Transcription capture microphone or system audio locally offline and save clean Markdown transcripts directly into your folder.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura native Tasks plugin showing Today, Next 7 days, All, and My lists views beside workspace folders',
					caption:
						'Noura Tasks ships as a first-party WebAssembly plugin with native desktop views backed by plain Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-rag-plugins',
				heading: 'Built-in long-running agents (Orbs) vs. desktop RAG plugins',
				paragraphs: [
					'AI in Joplin comes from desktop-only community plugins like Jarvis or AI Assistant. They help summarize a note, suggest tags, or run RAG chat queries over your local notebook while you sit at the keyboard, and stop there.',
					'Agent workflows have moved toward persistent, long-running agents that keep memory and run on schedules or workspace events. Today most people choose between running a DIY local daemon like OpenClaw themselves or handing files and credentials to cloud VMs like Claude Duet, Grok Bot, Meta Muse, and Manus. In 2026, Manus had to wipe months of user data during its Meta acquisition unwind, showing what happens when an agent’s files and history live on a vendor’s virtual machine.',
					'Noura builds long-running agents directly into the workspace through Orbs. Every Orb lives as plain Markdown instructions in your folder, keeps persistent Markdown memory right beside your notes, and runs on demand, on a schedule, or on workspace events like a completed meeting transcript.',
					'Safety boundaries live in Noura’s Rust runtime rather than hoping a prompt prevents leaks. Each Orb operates under signed per-device Grants that restrict folders, tools, and network hosts. Whenever a run reads untrusted external data (from the web, a shared note, or a tool response), Noura applies the Rule of Two and pauses outbound calls that try to carry workspace text off your device. Orbs work with BYOK API keys, ChatGPT Plus/Pro sign-in, or local Ollama models.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface operating on local Markdown files under explicit permission grants',
					caption:
						'Orbs run scheduled and event-driven routines directly on your Markdown folder under signed Grants and Rule of Two outbound checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'sync-web-clipper-and-mobile',
				heading: 'Sync choices, web clipping, and mobile maturity',
				paragraphs: [
					'Joplin has three clear advantages today: mature iOS and Android apps, a reliable browser web clipper for saving articles into notebooks, and free built-in E2EE sync over storage you already own (Dropbox, OneDrive, Nextcloud, WebDAV, S3, or Syncthing), alongside Joplin Cloud and Joplin Server.',
					'Noura is completely open source under the MIT license for both the desktop app and the official self-hosted E2EE sync server (deployable on SQLite or PostgreSQL at zero license cost). If you want hosted sync, Noura offers encrypted plans starting with a Free tier (100 MB, 1 workspace, up to 4 members), Standard ($4/mo billed yearly or $5 monthly, 1 GB), and Plus ($8/mo billed yearly or $10 monthly, 10 GB). Local offline use requires no account at all. Right now Noura ships natively for macOS, Windows, and Linux, while iOS and Android clients are still ahead on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. Joplin',
				paragraphs: [
					'Both apps are open source and support end-to-end encryption. They differ on how files sit on disk, native workflow tools, desktop runtime, and long-running agents.',
				],
				table: {
					headers: ['Capability', 'Noura', 'Joplin'],
					rows: [
						[
							'License',
							'MIT (desktop app and official sync server)',
							'AGPL-3.0-or-later (client; server components under separate terms)',
						],
						[
							'Storage format',
							'Human-named plain Markdown files; disposable external SQLite cache',
							'Authoritative local SQLite DB; opaque UUID-named .md blobs on sync targets',
						],
						[
							'External editors & Git',
							'Full direct editing and clean Git diffs; byte-for-byte preservation',
							'Editing sync target files directly breaks sync; requires export',
						],
						[
							'Desktop UI & runtime',
							'Native Rust + egui; clean layout and lower RAM usage',
							'Electron; classic three-pane utilitarian layout',
						],
						[
							'Tasks & Projects',
							'Built-in Tasks (Today, Next 7 days, All, My lists) & Projects (Board, List, Files)',
							'Checkbox to-do notes with single alarms; Kanban via community plugins',
						],
						[
							'Calendar',
							'Built-in Calendar (month, week, day) linked to dated tasks',
							'Community plugins only (such as Agenda or Calendar Notes)',
						],
						[
							'Voice & Transcription',
							'Built-in local offline Dictation & Meeting Transcription',
							'None built in',
						],
						[
							'AI & long-running agents',
							'Built-in AI chat & Orbs (Markdown memory, triggers, Grants, Rule of Two; BYOK, ChatGPT Plus/Pro, or Ollama)',
							'Desktop-only community RAG/summarization plugins (Jarvis, AI Assistant)',
						],
						[
							'Sync & encryption',
							'MIT self-hosted E2EE server (SQLite/PostgreSQL) or hosted E2EE from $0 Free (100 MB), $4/mo yr Standard, $8/mo yr Plus',
							'Free built-in E2EE via Dropbox, OneDrive, WebDAV, Nextcloud, S3, Syncthing, plus Joplin Cloud / Server',
						],
						[
							'Mobile & Web Clipper',
							'macOS, Windows, Linux today (mobile on roadmap); no browser clipper yet',
							'Mature macOS, Windows, Linux, iOS, Android, CLI, and official Web Clipper',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Choosing between Noura and Joplin',
				paragraphs: [
					'Stick with Joplin if iOS and Android apps today are non-negotiable, if your workflow centers on clipping web pages from Chrome or Firefox into notebooks, or if you want free E2EE sync directly over an existing Dropbox, OneDrive, or Nextcloud folder.',
					'Pick Noura if you want genuine human-readable Markdown files on disk instead of SQLite and UUID sync blobs, a calmer native Rust desktop app, built-in Tasks, Projects, Calendar, and offline meeting transcription, MIT-licensed self-hosted or hosted E2EE sync, and Orbs agents that run safely on your own folder.',
					'To try Noura with your current notes, use Joplin’s Export > MD - Markdown + Front Matter into a local folder, then open that folder directly in Noura on macOS, Windows, or Linux.',
				],
			},
		],
		takeaways: [
			'Joplin keeps an authoritative local SQLite database and writes opaque UUID-named files to sync targets; Noura stores ordinary human-named Markdown files and treats SQLite purely as a rebuildable cache.',
			'Noura replaces Joplin’s basic to-do notes and community calendar glue with native Rust Tasks, Projects, Calendar, and offline Meeting Transcription out of the box.',
			'Noura embeds persistent Orbs agents directly on your Markdown folder under signed Grants and Rule of Two checks, going well past desktop RAG chat plugins and avoiding cloud agent VMs.',
		],
		relatedLinks: [
			{
				label: 'SQLite as a disposable cache',
				href: '/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Sandboxing AI agents with the Rule of Two',
				href: '/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
			{
				label: 'Noura vs. TriliumNext',
				href: '/blog/noura-vs-trilium/',
			},
		],
		faqs: [
			{
				question: 'Can I move my Joplin notebooks into Noura?',
				answer:
					'Yes. In Joplin desktop, choose File > Export all > MD - Markdown + Front Matter to write your notebooks as readable folders and Markdown files on disk. Open that exported folder in Noura and your notes and subfolder hierarchy appear immediately, with no vendor import lock-in.',
			},
			{
				question:
					'Why can I edit Noura files in VS Code or Git, while editing Joplin sync files breaks sync?',
				answer:
					'Joplin’s sync directory contains serialized UUID blobs (like 1a2b3c4d...md) generated from its authoritative local SQLite database, so outside edits desynchronize Joplin’s metadata. Noura treats your readable Markdown folder as the single source of truth, detects external edits safely with revision checks, and uses SQLite only as a disposable search index.',
			},
			{
				question: 'How does Noura sync compare to Joplin’s cloud drive E2EE?',
				answer:
					'Joplin lets you run free E2EE sync over Dropbox, OneDrive, WebDAV, Nextcloud, S3, or Syncthing, as well as Joplin Cloud. Noura provides an official MIT-licensed self-hosted E2EE sync server on SQLite or PostgreSQL, plus hosted E2EE sync starting with a Free 100 MB tier (up to 4 members), Standard ($4/mo yearly), and Plus ($8/mo yearly).',
			},
			{
				question:
					'How are Noura Orbs different from Joplin AI plugins like Jarvis?',
				answer:
					'Joplin’s community AI plugins run interactive summarization or RAG queries on desktop while you prompt them. Noura Orbs are built-in long-running agents with Markdown instructions, persistent Markdown memory, scheduled and event triggers, signed per-device Grants, and Rule of Two checks that pause risky outbound calls when a run touches untrusted input.',
			},
			{
				question: 'Does Noura have iOS and Android apps like Joplin?',
				answer:
					'Not yet. Joplin ships mature iOS and Android apps today. Noura currently runs natively on macOS, Windows, and Linux, with mobile apps planned on the roadmap.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-joplin',
		title:
			'Noura vs Joplin : vrais dossiers Markdown, tâches natives et Orbs',
		metaTitle: 'Noura vs Joplin : Markdown lisible, tâches et Orbs | Noura',
		description:
			'Comparez Noura et Joplin : dossiers Markdown lisibles contre SQLite et fichiers UUID, interface Rust, Tâches, Projets, transcription et agents Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '8 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Joplin est depuis des années un remplaçant libre et fiable d’Evernote, avec des applications mobiles mûres et un chiffrement de bout en bout gratuit sur vos disques en ligne. Son dossier de synchronisation contient toutefois des fichiers UUID opaques adossés à une base SQLite maîtresse. Noura garde un vrai dossier Markdown lisible sur disque et y ajoute Tâches, Projets, Calendrier, transcription hors ligne et agents Orbs en Rust natif.',
		heroVisual: {
			src: '/blog/noura-vs-joplin.webp',
			alt: 'Comparatif Noura et Joplin opposant des dossiers Markdown lisibles à des fichiers de synchronisation UUID opaques',
			caption:
				'Noura travaille directement sur des dossiers Markdown aux noms lisibles, alors que Joplin s’appuie sur une base SQLite locale et des fichiers UUID.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'readable-folder-vs-uuid-blobs',
				heading:
					'De vrais dossiers Markdown face à SQLite et aux fichiers UUID',
				paragraphs: [
					'Joplin est un logiciel libre (AGPL-3.0-or-later) qui mérite sa réputation : carnets et étiquettes familiers façon Evernote, édition Markdown éprouvée, excellente extension de capture web et chiffrement de bout en bout intégré sur OneDrive, Dropbox, WebDAV, Nextcloud, S3 ou Syncthing.',
					'La surprise arrive souvent lorsqu’on inspecte les fichiers sur disque. Sur votre machine, la base SQLite locale de Joplin fait autorité. Quand vous synchronisez vers un dossier ou un nuage, Joplin écrit des fichiers plats nommés par identifiant interne, du type 1a2b3c4d9f8e7a6b5c4d3e2f1a0b9c8d.md, suivis de métadonnées sérialisées. Ces fichiers servent uniquement au protocole de synchronisation de Joplin : les modifier directement dans VS Code, Neovim ou un script casse la synchronisation ou crée des conflits.',
					'Noura enregistre chaque note, tâche, fiche de projet, entrée de calendrier, transcription et conversation IA comme un fichier Markdown au nom lisible dans vos propres dossiers. Ouvrez n’importe quel fichier dans un autre éditeur, suivez le dossier dans Git ou copiez-le sur un disque externe sans étape d’export. Les notes inchangées restent identiques octet pour octet, des identifiants stables survivent aux déplacements et index.sqlite reste hors de l’espace de travail comme cache jetable reconstruit depuis le disque s’il est supprimé.',
				],
				diagram: {
					src: '/blog/diagrams/noura-vs-joplin-folder-fr.webp',
					alt: 'Comparatif entre les fichiers de synchronisation à nom UUID de Joplin et les dossiers lisibles de Noura',
					caption: 'Joplin écrit des fichiers aux noms UUID qu’il ne faut pas modifier directement. Noura garde des noms lisibles et gère les éditions externes proprement.',
					width: 1840,
					height: 860,
				},
				figure: {
					src: '/screens/files.webp',
					alt: 'L’application Noura affichant des dossiers Markdown lisibles à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque note, tâche et fiche de projet dans Noura vit en fichier Markdown ordinaire dans des dossiers que vous nommez et maîtrisez.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'interface-and-rust-speed',
				heading: 'Rapidité de Rust natif et interface de bureau plus nette',
				paragraphs: [
					'Le client de bureau de Joplin repose sur Electron et conserve une mise en page utilitaire en trois volets héritée d’Evernote. Les extensions communautaires ajoutent onglets, calendriers ou tableaux Kanban, mais l’ensemble paraît daté et la consommation mémoire de Chromium augmente à mesure que la bibliothèque et les modules s’accumulent.',
					'Noura est compilé en Rust natif avec egui (via eframe) sur macOS, Windows et Linux. Le démarrage reste vif, l’usage de RAM reste bas et l’interface laisse respirer le texte. Au-delà des fichiers, de la recherche et de l’éditeur Markdown, chaque outil est une extension WebAssembly activable dossier par dossier dans Réglages > Extensions afin que chaque espace affiche uniquement ce dont vous avez besoin.',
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
				id: 'tasks-projects-calendar-voice',
				heading:
					'Tâches, Projets, Calendrier et transcription de réunions intégrés',
				paragraphs: [
					'Les tâches de Joplin sont avant tout des notes à case à cocher assorties d’une alarme unique dans un carnet. Cela dépanne pour un rappel rapide, mais montre vite ses limites pour planifier une semaine ou suivre des projets structurés. Afficher un calendrier passe par des extensions communautaires (comme Agenda ou Calendar Notes), et Joplin n’inclut ni dictée vocale ni transcription de réunions hors ligne.',
					'Noura livre des extensions WebAssembly officielles pour le travail quotidien dès l’installation, qui écrivent toutes en Markdown ordinaire dans votre dossier :',
				],
				bullets: [
					'Tâches offre les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Toutes (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets rassemble les chantiers en vues Tableau (Board), Liste (List) et Fichiers (Files) dans le même espace.',
					'Calendrier affiche des grilles mois, semaine et jour reliées à vos tâches datées, sans bricolage de modules tiers.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système localement hors ligne et enregistrent des transcriptions Markdown propres dans votre dossier.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Extension native Tâches de Noura affichant les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes près des dossiers',
					caption:
						'Noura Tâches fonctionne comme une extension WebAssembly officielle dotée de vues natives appuyées sur vos fichiers Markdown.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-rag-plugins',
				heading: 'Des agents durables intégrés (Orbs) face aux plugins RAG de bureau',
				paragraphs: [
					'Dans Joplin, l’IA passe par des extensions communautaires limitées au poste de bureau, comme Jarvis ou AI Assistant. Elles savent résumer une note, proposer des étiquettes ou répondre à une question par recherche RAG sur vos carnets lorsque vous les sollicitez manuellement.',
					'L’automatisation par agents évolue vers des agents persistants qui conservent une mémoire et s’exécutent sur horaire ou sur événement. Les utilisateurs hésitent souvent entre héberger eux-mêmes un démon local comme OpenClaw ou confier leurs fichiers et identifiants à une VM infonuagique comme Claude Duet, Grok Bot, Meta Muse ou Manus. En 2026, Manus a dû effacer des mois de données utilisateurs pendant le dénouement de son acquisition par Meta, illustrant le risque de laisser sa mémoire de travail dans une VM tierce.',
					'Noura intègre des agents durables directement dans votre espace local grâce aux Orbs. Chaque Orb se décrit en fichier Markdown, tient sa mémoire persistante en Markdown dans votre dossier et tourne à la demande, selon un horaire ou sur événement (par exemple dès la fin d’une transcription de réunion).',
					'Les garde-fous vivent dans le noyau Rust plutôt que dans un simple prompt. Chaque Orb agit dans les limites de ses autorisations signées par appareil (Grants) pour les dossiers, outils et hôtes réseau. Dès qu’une exécution lit une source externe non fiable (web, note partagée ou retour d’outil), Noura applique la règle de deux (Rule of Two) et suspend tout appel sortant contenant du texte privé avant qu’un octet ne quitte votre poste. Les Orbs fonctionnent avec vos clés API (BYOK), une session ChatGPT Plus/Pro ou des modèles locaux Ollama.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface IA et Orbs de Noura agissant sur des fichiers Markdown locaux avec autorisations explicites',
					caption:
						'Les Orbs exécutent des routines planifiées ou déclenchées sur votre dossier Markdown, encadrées par des Grants signés et la règle de deux.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'sync-web-clipper-and-mobile',
				heading: 'Synchronisation, capture web et maturité mobile',
				paragraphs: [
					'Joplin conserve trois atouts nets aujourd’hui : des applications iOS et Android mûres, une extension de capture web (Web Clipper) très fiable pour archiver des articles, et un chiffrement de bout en bout gratuit sur le stockage de votre choix (Dropbox, OneDrive, Nextcloud, WebDAV, S3 ou Syncthing), en plus de Joplin Cloud et Joplin Server.',
					'Noura est libre sous licence MIT pour l’application de bureau comme pour son serveur officiel de synchronisation chiffrée (auto-hébergeable sur SQLite ou PostgreSQL gratuitement). Si vous préférez un hébergement clé en main, la synchronisation chiffrée propose un forfait Gratuit (100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois annuel ou 5 $/mois mensuel, 1 Go) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go). L’usage local hors ligne ne demande aucun compte. Noura est livré aujourd’hui nativement sur macOS, Windows et Linux ; les clients iOS et Android suivent sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs Joplin',
				paragraphs: [
					'Les deux logiciels sont libres et proposent le chiffrement de bout en bout. Ils divergent sur l’accès aux fichiers sur disque, les outils intégrés, le moteur de bureau et les agents durables.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Joplin'],
					rows: [
						[
							'Licence',
							'MIT (application de bureau et serveur de synchro)',
							'AGPL-3.0-or-later (client ; composants serveur sous conditions propres)',
						],
						[
							'Format de stockage',
							'Fichiers Markdown lisibles ; cache SQLite externe jetable',
							'Base SQLite locale maîtresse ; fichiers .md nommés par UUID sur la cible de synchro',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe et suivis Git propres ; conservation octet pour octet',
							'Modifier les fichiers synchronisés casse la synchro ; export nécessaire',
						],
						[
							'Interface et moteur',
							'Rust natif + egui ; interface sobre et faible usage RAM',
							'Electron ; disposition classique en trois volets',
						],
						[
							'Tâches et Projets',
							'Extensions natives Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes) et Projets (Tableau, Liste, Fichiers)',
							'Notes à cocher avec alarme simple ; Kanban via extensions communautaires',
						],
						[
							'Calendrier',
							'Extension native Calendrier (mois, semaine, jour) reliée aux tâches datées',
							'Extensions communautaires uniquement (Agenda, Calendar Notes)',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées',
							'Aucune fonction intégrée',
						],
						[
							'IA et agents durables',
							'Chat IA et Orbs intégrés (mémoire Markdown, déclencheurs, Grants, règle de deux ; BYOK, ChatGPT Plus/Pro ou Ollama)',
							'Extensions communautaires RAG/résumé sur bureau uniquement (Jarvis, AI Assistant)',
						],
						[
							'Synchronisation et chiffrement',
							'Serveur E2EE auto-hébergé MIT (SQLite/PostgreSQL) ou hébergé dès 0 $ (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus',
							'E2EE gratuit via Dropbox, OneDrive, WebDAV, Nextcloud, S3, Syncthing, plus Joplin Cloud / Server',
						],
						[
							'Mobile et Web Clipper',
							'macOS, Windows, Linux (mobile sur la feuille de route) ; pas encore de Web Clipper',
							'macOS, Windows, Linux, iOS, Android, CLI et Web Clipper officiel mûrs',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Choisir entre Noura et Joplin',
				paragraphs: [
					'Restez sur Joplin si vous avez besoin dès aujourd’hui d’applications iOS et Android, si vous capturez beaucoup de pages web depuis Chrome ou Firefox dans vos carnets, ou si vous voulez synchroniser gratuitement en E2EE sur un compte Dropbox, OneDrive ou Nextcloud existant.',
					'Choisissez Noura si vous voulez de vrais dossiers Markdown lisibles sur disque plutôt qu’une base SQLite et des fichiers UUID, une application de bureau Rust plus nette, des modules Tâches, Projets, Calendrier et transcription hors ligne prêts d’emblée, une synchronisation E2EE sous licence MIT et des agents Orbs qui travaillent en sûreté sur vos fichiers.',
					'Pour tester Noura sur vos notes actuelles, utilisez Fichier > Exporter tout > MD - Markdown + Front Matter dans Joplin vers un dossier local, puis ouvrez ce dossier directement dans Noura sur macOS, Windows ou Linux.',
				],
			},
		],
		takeaways: [
			'Joplin s’appuie sur une base SQLite maîtresse et des fichiers UUID opaques pour la synchro ; Noura garde des fichiers Markdown aux noms lisibles et traite SQLite comme un cache jetable.',
			'Noura remplace les notes à cocher et les extensions tierces de calendrier par Tâches, Projets, Calendrier et la transcription de réunions hors ligne en Rust natif.',
			'Au-delà des plugins RAG manuels ou des VM cloud, Noura intègre des agents durables Orbs directement sur votre dossier Markdown avec Grants signés et règle de deux.',
		],
		relatedLinks: [
			{
				label: 'SQLite comme cache jetable',
				href: '/fr/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Encadrer les agents IA avec la règle de deux',
				href: '/fr/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
			{
				label: 'Noura vs TriliumNext',
				href: '/fr/blog/noura-vs-trilium/',
			},
		],
		faqs: [
			{
				question: 'Puis-je transférer mes carnets Joplin dans Noura ?',
				answer:
					'Oui. Depuis Joplin sur ordinateur, choisissez Fichier > Exporter tout > MD - Markdown + Front Matter pour enregistrer vos carnets sous forme de dossiers et de fichiers Markdown lisibles. Ouvrez ensuite ce dossier dans Noura pour retrouver immédiatement vos notes et votre arborescence.',
			},
			{
				question:
					'Pourquoi puis-je éditer les fichiers Noura dans VS Code ou Git alors que modifier les fichiers synchronisés de Joplin pose problème ?',
				answer:
					'Le dossier de synchronisation de Joplin stocke des fichiers techniques nommés par UUID (comme 1a2b3c4d...md) générés depuis sa base SQLite maîtresse : toute édition directe désynchronise ses métadonnées. Noura considère votre dossier Markdown lisible comme unique source de vérité, détecte les modifications externes par contrôle de révision et n’utilise SQLite que comme index jetable.',
			},
			{
				question:
					'Comment la synchronisation de Noura se compare-t-elle à l’E2EE de Joplin sur nuage tiers ?',
				answer:
					'Joplin offre une synchronisation E2EE gratuite sur Dropbox, OneDrive, WebDAV, Nextcloud, S3 ou Syncthing, ainsi que Joplin Cloud. Noura propose un serveur officiel E2EE sous licence MIT à auto-héberger sur SQLite ou PostgreSQL, et une synchronisation hébergée chiffrée dès 0 $ (100 Mo, jusqu’à 4 membres), Standard à 4 $/mois annuel et Plus à 8 $/mois annuel.',
			},
			{
				question:
					'En quoi les Orbs de Noura diffèrent-ils des plugins IA de Joplin comme Jarvis ?',
				answer:
					'Les extensions IA de Joplin exécutent des résumés ou des recherches RAG sur ordinateur uniquement quand vous les interrogez. Les Orbs sont des agents durables intégrés avec consignes et mémoire en Markdown, horaires ou déclencheurs, Grants signés par appareil et règle de deux qui met en pause tout appel sortant risqué après lecture d’une donnée externe.',
			},
			{
				question: 'Noura propose-t-il des applications iOS et Android comme Joplin ?',
				answer:
					'Pas encore. Joplin dispose aujourd’hui d’applications iOS et Android mûres. Noura fonctionne nativement sur macOS, Windows et Linux, et les clients mobiles sont prévus sur la feuille de route.',
			},
		],
	},
	es: {
		slug: 'noura-vs-joplin',
		title:
			'Noura vs. Joplin: carpetas Markdown legibles, tareas nativas y Orbs',
		metaTitle: 'Noura vs. Joplin: Markdown real, tareas y Orbs | Noura',
		description:
			'Compara Noura y Joplin: carpetas Markdown legibles frente a SQLite y archivos UUID, interfaz en Rust, Tareas, Proyectos, transcripción local y agentes Orbs.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '8 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Joplin lleva años siendo un reemplazo abierto y confiable de Evernote, con aplicaciones móviles maduras y cifrado de extremo a extremo gratuito sobre servicios en la nube. Aun así, su carpeta de sincronización guarda archivos con nombres UUID opacos respaldados por una base SQLite que manda sobre todo. Noura trabaja sobre una carpeta Markdown normal en tu disco y suma Tareas, Proyectos, Calendario, transcripción sin conexión y agentes Orbs en una aplicación nativa en Rust.',
		heroVisual: {
			src: '/blog/noura-vs-joplin.webp',
			alt: 'Comparativa entre Noura y Joplin que contrasta carpetas Markdown legibles con archivos de sincronización UUID opacos',
			caption:
				'Noura trabaja directamente sobre carpetas Markdown con nombres legibles, mientras que Joplin depende de una base SQLite local y archivos de sincronización con nombres UUID.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'readable-folder-vs-uuid-blobs',
				heading:
					'Carpetas Markdown reales frente a SQLite y archivos UUID opacos',
				paragraphs: [
					'Joplin es software libre (AGPL-3.0-or-later) y se ha ganado a sus usuarios por buenas razones: libretas y etiquetas familiares, edición Markdown estable, un excelente recortador web para el navegador y cifrado de extremo a extremo integrado sobre OneDrive, Dropbox, WebDAV, Nextcloud, S3 o Syncthing.',
					'La sorpresa suele llegar al abrir la carpeta donde Joplin guarda los datos. En tu equipo, la base de datos SQLite local de Joplin es la fuente principal. Cuando sincronizas hacia una carpeta o un servicio en la nube, Joplin escribe archivos planos nombrados con identificadores internos como 1a2b3c4d9f8e7a6b5c4d3e2f1a0b9c8d.md y un pie de metadatos serializados. Esos archivos existen para el protocolo interno de sincronización de Joplin: editarlos en VS Code, Neovim o desde un script rompe la sincronización o provoca conflictos.',
					'Noura guarda cada nota, tarea, resumen de proyecto, evento de calendario, transcripción y chat de IA como un archivo Markdown con nombre legible dentro de las carpetas que tú organices. Puedes abrir cualquier archivo en otro editor, revisar cambios con Git o copiar la carpeta a un disco externo sin exportar nada. Las notas sin cambios permanecen idénticas byte por byte, los identificadores estables sobreviven a movimientos y renombrados, y index.sqlite vive fuera del espacio de trabajo como caché desechable que Noura reconstruye desde el disco si lo borras.',
				],
				diagram: {
					src: '/blog/diagrams/noura-vs-joplin-folder-es.webp',
					alt: 'Comparación entre los archivos de sincronización con nombres UUID y metadatos internos de Joplin frente a las carpetas y archivos Markdown legibles de Noura',
					caption:
						'Los destinos de sincronización de Joplin usan nombres UUID opacos y advierten contra ediciones directas. Noura mantiene carpetas legibles y protege las ediciones externas con comprobaciones de revisión.',
					width: 1840,
					height: 860,
				},
				figure: {
					src: '/screens/files.webp',
					alt: 'Aplicación de escritorio de Noura mostrando carpetas Markdown legibles junto a una nota abierta en el editor nativo en Rust',
					caption:
						'Cada nota, tarea y ficha de proyecto en Noura existe como un archivo Markdown normal dentro de las carpetas que tú nombras y controlas.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'interface-and-rust-speed',
				heading: 'Velocidad nativa en Rust y una interfaz más limpia',
				paragraphs: [
					'El cliente de escritorio de Joplin corre sobre Electron con un diseño utilitario de tres paneles inspirado en el Evernote clásico. Instalar plugins comunitarios para añadir pestañas, calendarios o tableros Kanban funciona, pero la interfaz se siente anticuada y el consumo de memoria de Chromium crece conforme aumentan tus notas y plugins.',
					'Noura está escrita de forma nativa en Rust con egui (mediante eframe) para macOS, Windows y Linux. Arranca rápido, consume poca RAM y mantiene una pantalla despejada. Todo lo que va más allá de archivos, búsqueda y el editor Markdown llega como plugins WebAssembly que puedes activar o desactivar carpeta por carpeta en Ajustes > Complementos, para que cada espacio muestre solo las herramientas que usas ahí.',
				],
				figure: {
					src: '/blog/apps/joplin.webp',
					alt: 'Interfaces de escritorio y móvil de Joplin mostrando libretas, etiquetas, lista de notas, lista de tareas, tabla e imágenes',
					caption:
						'Joplin en escritorio y móvil con libretas y etiquetas a la izquierda, lista de notas buscable y una nota con listas de verificación, tabla e imágenes adjuntas.',
					width: 1920,
					height: 1170,
				},
			},
			{
				id: 'tasks-projects-calendar-voice',
				heading:
					'Tareas, Proyectos, Calendario y transcripción de reuniones sin conexión',
				paragraphs: [
					'Joplin incluye tareas pendientes que funcionan como notas con casilla de verificación y una alarma opcional dentro de una libreta. Sirven para recordatorios rápidos, pero se quedan cortas cuando planificas semanas completas o proyectos de varias etapas. Ver una cuadrícula de calendario exige plugins comunitarios como Agenda o Calendar Notes, y Joplin carece de dictado por voz o transcripción de reuniones sin conexión.',
					'Noura incluye de serie plugins WebAssembly oficiales para el trabajo diario, y todos guardan sus datos en Markdown normal dentro de tu carpeta:',
				],
				bullets: [
					'Tareas ofrece vistas dedicadas de Hoy, Próximos 7 días, Todas y Mis listas, con fechas límite, prioridades y enlaces directos a tus notas.',
					'Proyectos organiza iniciativas más grandes en vistas de Tablero, Lista y Archivos dentro del mismo espacio.',
					'Calendario muestra vistas de mes, semana y día junto a tus tareas con fecha, sin depender de plugins de terceros.',
					'Dictado y Transcripción de reuniones capturan el micrófono o el audio del sistema localmente sin conexión y guardan transcripciones limpias en Markdown directo en tu carpeta.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Plugin nativo de Tareas en Noura mostrando las vistas Hoy, Próximos 7 días, Todas y Mis listas junto a las carpetas del espacio de trabajo',
					caption:
						'Tareas de Noura viene como plugin WebAssembly oficial con vistas de escritorio nativas respaldadas por archivos Markdown simples.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-rag-plugins',
				heading:
					'Agentes persistentes integrados (Orbs) frente a plugins RAG de escritorio',
				paragraphs: [
					'En Joplin, la IA depende de plugins comunitarios exclusivos de escritorio como Jarvis o AI Assistant. Sirven para resumir una nota, sugerir etiquetas o hacer consultas RAG sobre tus libretas mientras estás frente a la pantalla, y hasta ahí llegan.',
					'El trabajo con agentes ha avanzado hacia agentes persistentes que conservan memoria y se ejecutan según horarios o eventos del espacio de trabajo. Hoy la mayoría elige entre mantener un demonio local por su cuenta como OpenClaw o entregar archivos y credenciales a máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus. En 2026, Manus tuvo que borrar meses de datos de usuarios durante el cierre de su adquisición por Meta, dejando claro lo que pasa cuando los archivos y el historial de un agente viven en la máquina virtual de un tercero.',
					'Noura integra agentes persistentes directamente en el espacio de trabajo mediante Orbs. Cada Orb vive como instrucciones en Markdown plano en tu carpeta, guarda su memoria persistente en Markdown junto a tus notas y corre bajo demanda, por horario o ante eventos como el cierre de una transcripción de reunión.',
					'Los límites de seguridad viven en el entorno de ejecución en Rust en lugar de confiar en que un prompt evite fugas. Cada Orb opera bajo Grants firmados por dispositivo que restringen carpetas, herramientas y servidores de red. Cada vez que una ejecución lee datos externos no confiables (de la web, una nota compartida o la respuesta de una herramienta), Noura aplica la Regla de Dos y pausa las llamadas salientes que intenten sacar texto del espacio de trabajo fuera de tu equipo. Los Orbs funcionan con claves API propias (BYOK), inicio de sesión de ChatGPT Plus/Pro o modelos locales con Ollama.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat IA y Orbs en Noura operando sobre archivos Markdown locales bajo permisos explícitos',
					caption:
						'Los Orbs ejecutan rutinas programadas y por eventos directamente sobre tu carpeta Markdown bajo Grants firmados y comprobaciones de la Regla de Dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'sync-web-clipper-and-mobile',
				heading: 'Opciones de sincronización, recortador web y madurez móvil',
				paragraphs: [
					'Joplin mantiene tres ventajas claras hoy: aplicaciones maduras para iOS y Android, un recortador web confiable para guardar artículos en tus libretas y cifrado E2EE integrado y gratuito sobre almacenamiento que ya tengas (Dropbox, OneDrive, Nextcloud, WebDAV, S3 o Syncthing), además de Joplin Cloud y Joplin Server.',
					'Noura es completamente de código abierto bajo licencia MIT tanto para la aplicación de escritorio como para el servidor oficial de sincronización cifrada de extremo a extremo (autoalojable en SQLite o PostgreSQL sin costo de licencia). Si prefieres sincronización alojada, Noura ofrece planes cifrados desde un plan Gratis (100 MB, 1 espacio de trabajo, hasta 4 miembros), Standard ($4/mes con facturación anual o $5 mensual, 1 GB) y Plus ($8/mes anual o $10 mensual, 10 GB). El uso local sin conexión no requiere cuenta. Hoy Noura corre de forma nativa en macOS, Windows y Linux, mientras que los clientes para iOS y Android siguen en la hoja de ruta.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa lado a lado: Noura vs. Joplin',
				paragraphs: [
					'Ambas aplicaciones son de código abierto y ofrecen cifrado de extremo a extremo. Se diferencian en cómo guardan los archivos en disco, las herramientas de flujo de trabajo nativas, el motor de escritorio y los agentes persistentes.',
				],
				table: {
					headers: ['Capacidad', 'Noura', 'Joplin'],
					rows: [
						[
							'Licencia',
							'MIT (aplicación de escritorio y servidor oficial de sincronización)',
							'AGPL-3.0-or-later (cliente; componentes de servidor bajo condiciones propias)',
						],
						[
							'Formato de almacenamiento',
							'Archivos Markdown con nombres legibles; caché SQLite externa desechable',
							'Base SQLite local principal; archivos .md con nombres UUID opacos en destinos de sincronización',
						],
						[
							'Editores externos y Git',
							'Edición directa completa y diffs limpios en Git; conservación byte por byte',
							'Editar los archivos sincronizados directamente rompe la sincronización; requiere exportar',
						],
						[
							'Interfaz y motor de escritorio',
							'Rust nativo + egui; diseño limpio y menor uso de RAM',
							'Electron; diseño clásico utilitario de tres paneles',
						],
						[
							'Tareas y Proyectos',
							'Tareas integradas (Hoy, Próximos 7 días, Todas, Mis listas) y Proyectos (Tablero, Lista, Archivos)',
							'Notas con casilla de verificación y alarma simple; Kanban mediante plugins comunitarios',
						],
						[
							'Calendario',
							'Calendario integrado (mes, semana, día) vinculado a tareas con fecha',
							'Solo mediante plugins comunitarios (como Agenda o Calendar Notes)',
						],
						[
							'Voz y transcripción',
							'Dictado y Transcripción de reuniones locales y sin conexión integrados',
							'Sin funciones integradas',
						],
						[
							'IA y agentes persistentes',
							'Chat IA y Orbs integrados (memoria Markdown, disparadores, Grants, Regla de Dos; BYOK, ChatGPT Plus/Pro u Ollama)',
							'Plugins comunitarios de RAG/resumen solo en escritorio (Jarvis, AI Assistant)',
						],
						[
							'Sincronización y cifrado',
							'Servidor E2EE autoalojado MIT (SQLite/PostgreSQL) o alojado desde $0 Gratis (100 MB), $4/mes anual Standard, $8/mes anual Plus',
							'E2EE gratuito vía Dropbox, OneDrive, WebDAV, Nextcloud, S3, Syncthing, además de Joplin Cloud / Server',
						],
						[
							'Móvil y recortador web',
							'macOS, Windows y Linux hoy (móvil en hoja de ruta); sin recortador de navegador todavía',
							'Apps maduras en macOS, Windows, Linux, iOS, Android, CLI y Web Clipper oficial',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Cómo elegir entre Noura y Joplin',
				paragraphs: [
					'Quédate con Joplin si necesitas aplicaciones para iOS y Android desde hoy, si tu rutina gira en torno a recortar páginas web desde Chrome o Firefox hacia libretas, o si buscas sincronización E2EE gratuita directamente sobre una cuenta de Dropbox, OneDrive o Nextcloud que ya pagas.',
					'Elige Noura si prefieres archivos Markdown reales y legibles en disco en vez de SQLite y archivos UUID, una aplicación de escritorio en Rust más serena, Tareas, Proyectos, Calendario y transcripción de reuniones sin conexión de serie, sincronización E2EE bajo licencia MIT y agentes Orbs que trabajen de forma segura sobre tu propia carpeta.',
					'Para probar Noura con tus notas actuales, usa Exportar > MD - Markdown + Front Matter en Joplin hacia una carpeta local y abre esa carpeta directamente en Noura en macOS, Windows o Linux.',
				],
			},
		],
		takeaways: [
			'Joplin depende de una base SQLite local principal y escribe archivos con nombres UUID opacos en los destinos de sincronización; Noura guarda archivos Markdown con nombres legibles y usa SQLite solo como caché reconstruible.',
			'Noura sustituye las notas con casillas y los plugins comunitarios de calendario de Joplin por Tareas, Proyectos, Calendario y Transcripción de reuniones sin conexión en Rust nativo.',
			'Noura integra agentes persistentes Orbs directamente sobre tu carpeta Markdown con Grants firmados y comprobaciones de la Regla de Dos, yendo más allá de los plugins RAG de escritorio y sin recurrir a máquinas virtuales en la nube.',
		],
		relatedLinks: [
			{
				label: 'SQLite como caché desechable',
				href: '/es/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Aislar agentes de IA con la Regla de Dos',
				href: '/es/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
			{
				label: 'Noura vs. TriliumNext',
				href: '/es/blog/noura-vs-trilium/',
			},
		],
		faqs: [
			{
				question: '¿Puedo migrar mis libretas de Joplin a Noura?',
				answer:
					'Sí. En Joplin de escritorio, elige Archivo > Exportar todo > MD - Markdown + Front Matter para guardar tus libretas como carpetas legibles y archivos Markdown en disco. Abre esa carpeta exportada en Noura y tus notas y subcarpetas aparecerán de inmediato, sin ataduras de importación.',
			},
			{
				question:
					'¿Por qué puedo editar archivos de Noura en VS Code o Git mientras que editar los archivos sincronizados de Joplin rompe la sincronización?',
				answer:
					'La carpeta de sincronización de Joplin guarda archivos serializados con nombres UUID (como 1a2b3c4d...md) generados desde su base SQLite local principal, por lo que cualquier cambio externo desincroniza sus metadatos. Noura trata tu carpeta Markdown legible como la única fuente de verdad, detecta cambios externos de forma segura con comprobaciones de revisión y usa SQLite solo como índice de búsqueda desechable.',
			},
			{
				question:
					'¿Cómo se compara la sincronización de Noura con el E2EE en la nube de Joplin?',
				answer:
					'Joplin permite sincronizar con E2EE gratis sobre Dropbox, OneDrive, WebDAV, Nextcloud, S3 o Syncthing, además de Joplin Cloud. Noura ofrece un servidor oficial de sincronización E2EE bajo licencia MIT autoalojable en SQLite o PostgreSQL, y sincronización E2EE alojada desde un plan Gratis de 100 MB (hasta 4 miembros), Standard ($4/mes anual) y Plus ($8/mes anual).',
			},
			{
				question:
					'¿En qué se diferencian los Orbs de Noura de plugins de IA de Joplin como Jarvis?',
				answer:
					'Los plugins comunitarios de IA en Joplin ejecutan resúmenes interactivos o consultas RAG en escritorio solo cuando les escribes. Los Orbs de Noura son agentes persistentes integrados con instrucciones en Markdown, memoria Markdown duradera, disparadores por horario y eventos, Grants firmados por dispositivo y comprobaciones de la Regla de Dos que pausan llamadas salientes riesgosas tras leer datos externos.',
			},
			{
				question:
					'¿Noura tiene aplicaciones para iOS y Android como Joplin?',
				answer:
					'Todavía no. Joplin ya cuenta con aplicaciones maduras para iOS y Android. Noura funciona de forma nativa en macOS, Windows y Linux, con las aplicaciones móviles previstas en la hoja de ruta.',
			},
		],
	},
};
