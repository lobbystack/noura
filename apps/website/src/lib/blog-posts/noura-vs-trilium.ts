import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-trilium',
		title:
			'Noura vs. TriliumNext: Plain Markdown Files, Tasks, and Orbs Beyond SQLite',
		metaTitle: 'Noura vs. TriliumNext: Markdown Files, Tasks & Orbs | Noura',
		description:
			'Compare Noura and TriliumNext on plain Markdown files vs. SQLite storage, native Rust UI, Tasks, Calendar, MIT encrypted sync, and Orbs agents.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '8 min read',
		author: 'Noura Team',
		lead: 'TriliumNext excels at deep personal wikis inside a self-hosted SQLite database. Noura takes a different path: plain Markdown files in one folder on disk, a native Rust desktop interface, built-in Tasks, Projects, Calendar, offline transcription, and long-running Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-trilium.webp',
			alt: 'Noura vs. TriliumNext comparison showing plain Markdown workspace files beside an SQLite note tree',
			caption:
				'Noura stores notes, tasks, projects, calendar items, and agent memory as ordinary Markdown files, while TriliumNext keeps its note tree inside SQLite.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'storage-files-vs-sqlite',
				heading: 'Plain Markdown files vs. a single SQLite database',
				paragraphs: [
					'After original creator zadam stepped back, the community took over development in June 2025 under TriliumNext/Trilium (AGPL-3.0). People stay with TriliumNext for good reasons: an infinite note tree with note cloning and hoisting, rich-text editing in CKEditor 5, promoted attributes, and built-in JavaScript scripting.',
					'Those graph features rely on keeping every note, HTML body, relation, and attachment inside one SQLite file called document.db. That choice makes cloning a note under three parent folders easy inside TriliumNext, while cutting the same notes off from the rest of your computer. You cannot edit live notes in VS Code or Neovim, track changes line by line in Git, or let another local tool read the folder directly. Exporting creates a one-time snapshot you have to re-export after later edits.',
					'In Noura, every note, task, project brief, calendar entry, transcript, and AI conversation lives as an ordinary Markdown file inside one folder on your disk. Unchanged files remain byte-for-byte identical when opened and closed, and stable object IDs stay intact when you move or rename a file in Noura or in Finder. Noura keeps a local SQLite search index strictly outside the workspace as a disposable cache: delete it and Noura rebuilds the exact same state from your files.',
				],
				diagram: {
					src: '/blog/diagrams/noura-vs-trilium-storage-en.webp',
					alt: 'Comparison of TriliumNext storing HTML notes and scripts in document.db versus Noura storing plain Markdown with an external rebuildable index.sqlite cache',
					caption: 'TriliumNext centers on document.db and custom JS scripts. Noura stores ordinary Markdown in your folder and keeps index.sqlite outside as a disposable cache.',
					width: 1840,
					height: 820,
				},
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every item in Noura maps to an ordinary file on disk that you can back up, version in Git, or open in another editor at any time.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'interface-and-runtime',
				heading: 'A calmer native Rust app vs. a dense Electron tree',
				paragraphs: [
					'TriliumNext runs on Electron and web technologies. Its interface prioritizes dense power-user controls: multi-level left trees, attribute strips, ribbon tabs, and script panes. If you enjoy tuning CSS themes and writing backend scripts, that density pays off. For everyday writing and planning, the screen often feels crowded.',
					'Noura is written natively in Rust with egui (via eframe) for macOS, Windows, and Linux. Starting the app feels quick, memory stays low compared to a Chromium-based desktop runtime, and the workspace opens to a clean writing surface with clear spacing. Each feature outside the file tree and Markdown editor is a WebAssembly plugin you can switch on or off per folder in Settings > Plugins, so a writing folder never carries task bars or agent panels you do not need.',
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
				id: 'tasks-calendar-and-transcription',
				heading:
					'Built-in Tasks, Projects, Calendar, and offline meeting transcription',
				paragraphs: [
					'TriliumNext includes a handy #calendarRoot journal tree for Day Notes, which works well for daily logs. Beyond daily notes, TriliumNext has no native first-party task manager, project board, or audio transcription. Turning it into a task tracker means wiring templates, promoted attributes, and custom JavaScript widgets.',
					'Noura ships built-in WebAssembly plugins for daily work out of the box alongside notes, all saving plain Markdown files in your folder:',
				],
				bullets: [
					'Tasks gives you Today, Next 7 days, All, and My lists views with due dates, priorities, and one-click links to related notes.',
					'Projects organizes multi-step work across Board, List, and Files views backed by your workspace folder.',
					'Calendar renders month, week, and day schedules alongside your dated tasks, without custom query code.',
					'Dictation and Meeting Transcription capture microphone or system audio and transcribe locally offline on your computer, writing clean Markdown notes with zero cloud upload.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura native Calendar plugin showing month and schedule views alongside dated workspace tasks',
					caption:
						'Noura Calendar pulls dated tasks and schedule entries straight from your Markdown folder through a built-in WebAssembly plugin.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-basic-chat',
				heading: 'Long-running workspace agents (Orbs) vs. basic LLM chat',
				paragraphs: [
					'AI inside note apps used to mean a chat sidebar that summarized the page in front of you. TriliumNext still sits in that lane: you can wire up basic LLM provider chat extensions, while any recurring workflow, memory, or permission control is left to manual scripts.',
					'Agent work has moved toward persistent, long-running agents that act on schedules and events. People currently split between two awkward extremes: maintaining a DIY local daemon like OpenClaw on their own box, or handing files and credentials to cloud VMs like Claude Duet, Grok Bot, Meta Muse, and Manus. In 2026, Manus had to wipe months of user data during its Meta acquisition unwind, showing what happens when agent memory and files sit on a vendor’s virtual machine.',
					'Noura builds long-running agents directly into your local workspace through Orbs. An Orb is defined as a plain Markdown file with instructions, keeps persistent Markdown memory inside your folder, and runs on demand, on a schedule, or when a workspace event fires (such as a finished meeting transcript).',
					'Security sits in the Rust runtime rather than trusting the model to refuse bad prompts. Each Orb runs under signed per-device Grants limiting which folders, tools, and network hosts it can touch. When a run reads untrusted input from the web, a shared edit, or a tool response, Noura enforces the Rule of Two and pauses before outbound calls can send workspace text off your machine. Orbs work with your own API keys (BYOK), ChatGPT Plus/Pro sign-in, or local Ollama models.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown workspace files with scoped permissions',
					caption:
						'Orbs read and update your Markdown workspace on schedules or triggers, keeping persistent memory in plain files under signed Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'sync-licensing-and-mobile',
				heading: 'Self-hosted sync, licensing, and mobile support',
				paragraphs: [
					'TriliumNext deserves credit for its free Docker self-hosted sync server and full web UI under AGPL-3.0. Point a browser at your server and you can edit your entire note tree from any machine. The main operational friction is strict client-server version locking: when the server upgrades, desktop clients must match the exact version before sync resumes. Notes on the server also stay readable to the host unless you individually mark them as protected notes.',
					'On phones, TriliumNext offers a responsive mobile web frontend against your self-hosted server plus an official Capacitor Android app with a local offline database. The Android app syncs only while open (no background sync), and there is still no official iOS app.',
					'Noura releases both its desktop app and its official sync server under the MIT license. You can work offline forever with no account, self-host the end-to-end encrypted sync server on SQLite or PostgreSQL for $0, or choose hosted E2EE sync: Free (100 MB, 1 workspace, up to 4 members), Standard ($4/mo yearly or $5 monthly, 1 GB), or Plus ($8/mo yearly or $10 monthly, 10 GB). Because all synced bytes are encrypted before leaving your device, the server never sees plaintext notes. Today Noura ships natively on macOS, Windows, and Linux; iOS and Android apps are still ahead on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. TriliumNext',
				paragraphs: [
					'Both tools are open source, offline-capable, and free to self-host. They split on file ownership, daily workflow defaults, agent automation, and browser access.',
				],
				table: {
					headers: ['Capability', 'Noura', 'TriliumNext'],
					rows: [
						[
							'License',
							'MIT (desktop app and sync server)',
							'AGPL-3.0 (community continuation since June 2025)',
						],
						[
							'Storage format',
							'Plain Markdown files in one folder; disposable external SQLite cache',
							'Single SQLite database (document.db) storing HTML notes and attachments',
						],
						[
							'External editors & Git',
							'Full live compatibility; unchanged files stay byte-for-byte identical',
							'No live folder editing; requires export snapshots',
						],
						[
							'Desktop UI & runtime',
							'Native Rust + egui; calm layout and low memory footprint',
							'Electron / web runtime; dense power-user tree and attribute panels',
						],
						[
							'Note structure',
							'Standard folders with stable object IDs that survive moves and renames',
							'Infinite note tree with note cloning, hoisting, and promoted attributes',
						],
						[
							'Tasks & Projects',
							'Built-in Tasks (Today, Next 7 days, All, My lists) & Projects (Board, List, Files)',
							'No native task manager; requires templates, attributes, and JS scripts',
						],
						[
							'Calendar & Day Notes',
							'Built-in Calendar (month, week, day) wired to dated tasks',
							'Built-in #calendarRoot Day Notes hierarchy',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription plugins',
							'None built in',
						],
						[
							'AI & long-running agents',
							'Built-in AI chat & Orbs (Markdown memory, triggers, Grants, Rule of Two; BYOK, ChatGPT Plus/Pro, or Ollama)',
							'Basic LLM provider chat extensions; no integrated long-running agent runtime',
						],
						[
							'Sync & encryption',
							'MIT self-hosted E2EE server (SQLite/PostgreSQL) or hosted E2EE from $0 Free (100 MB), $4/mo yr Standard, $8/mo yr Plus',
							'Free Docker self-hosted sync + web UI; version-locked client/server; per-note protected encryption',
						],
						[
							'Platforms',
							'macOS, Windows, Linux (mobile on roadmap)',
							'macOS, Windows, Linux, self-hosted web UI, Capacitor Android (no background sync), no official iOS app',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which one fits your workflow',
				paragraphs: [
					'Stay with TriliumNext if you depend on note cloning inside a deep graph, rely on opening a self-hosted web UI from locked-down work computers, enjoy scripting custom widgets in JavaScript against a local SQLite tree, or want an Android viewer synced to your Docker box today.',
					'Choose Noura if you want plain Markdown files on disk that work with Git and other editors, a calmer native Rust desktop app, built-in Tasks, Projects, Calendar, and offline meeting transcription without writing scripts, MIT-licensed E2EE sync, and persistent Orbs agents with local memory and strict outbound safety checks.',
					'To test Noura alongside your current setup, export a subset of your TriliumNext tree as Markdown, open that folder in Noura for macOS, Windows, or Linux, and turn on only the plugins you want in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'TriliumNext stores HTML notes inside one SQLite database (document.db); Noura keeps plain Markdown files in a normal folder and treats SQLite strictly as a rebuildable cache.',
			'Noura ships native Rust Tasks, Projects, Calendar, and offline Meeting Transcription out of the box, replacing the custom templates and JavaScript scripts TriliumNext needs for task tracking.',
			'Noura embeds Orbs directly on your Markdown folder with persistent memory, triggers, signed Grants, and Rule of Two safety gating, replacing basic LLM chat sidebars and cloud agent VMs.',
		],
		relatedLinks: [
			{
				label: 'SQLite as a disposable cache',
				href: '/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Self-host encrypted Markdown sync',
				href: '/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Noura vs. Joplin',
				href: '/blog/noura-vs-joplin/',
			},
		],
		faqs: [
			{
				question: 'Can I migrate my notes from TriliumNext to Noura?',
				answer:
					'Yes. In TriliumNext, export your root note or chosen branch as Markdown (ZIP), extract the folder onto your drive, and open that folder directly in Noura. Standard note text and subfolder hierarchy carry over cleanly; Trilium-specific JavaScript scripts, note clones, and promoted attributes will need to be adapted to Noura folders, Tasks, or Orbs.',
			},
			{
				question:
					'Why does Noura keep plain Markdown files instead of a single SQLite database like TriliumNext?',
				answer:
					'Putting canonical data in ordinary Markdown files means your notes stay readable in any text editor, diff cleanly in Git, and work directly with local scripts or external AI tools. Noura still uses SQLite under the hood for fast full-text search, strictly as a disposable cache outside your workspace folder.',
			},
			{
				question:
					'How does Noura sync compare to TriliumNext Docker self-hosting?',
				answer:
					'TriliumNext gives you a free Docker sync server with a full browser UI, but requires clients and server to stay on matching versions and leaves unflagged notes unencrypted on the server. Noura ships an MIT-licensed self-hosted sync server (SQLite or PostgreSQL) and optional hosted plans starting at $0 (100 MB), all end-to-end encrypted before bytes leave your device.',
			},
			{
				question:
					'How are Noura Orbs different from TriliumNext LLM chat or cloud agents like Manus?',
				answer:
					'Basic chat sidebars only answer when you prompt them, while cloud VM agents keep your files and history on vendor servers (Manus had to wipe months of user data during its 2026 Meta acquisition unwind). Noura Orbs run on schedules and triggers right over your local Markdown folder, storing memory in plain files under signed Grants and Rule of Two outbound checks.',
			},
			{
				question: 'How do Noura and TriliumNext compare on mobile?',
				answer:
					'TriliumNext offers a self-hosted mobile web UI and a Capacitor Android app (without background sync), with no official iOS app. Noura currently ships native desktop builds for macOS, Windows, and Linux, with iOS and Android apps planned on the roadmap.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-trilium',
		title:
			'Noura vs TriliumNext : fichiers Markdown, tâches et Orbs hors de SQLite',
		metaTitle: 'Noura vs TriliumNext : Markdown, tâches et Orbs | Noura',
		description:
			'Comparez Noura et TriliumNext : fichiers Markdown contre base SQLite, interface Rust, Tâches, Calendrier, synchro MIT chiffrée et agents Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '8 min de lecture',
		author: 'L’équipe Noura',
		lead: 'TriliumNext excelle pour bâtir un wiki personnel profond dans une base SQLite auto-hébergée. Noura suit une autre voie : des fichiers Markdown ordinaires dans un dossier, une interface native en Rust, Tâches, Projets, Calendrier, transcription hors ligne et des agents durables nommés Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-trilium.webp',
			alt: 'Comparatif Noura et TriliumNext illustrant un dossier Markdown local face à une arborescence SQLite',
			caption:
				'Noura enregistre notes, tâches, projets, calendrier et mémoire d’agents en fichiers Markdown ordinaires, tandis que TriliumNext range toute son arborescence dans SQLite.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'storage-files-vs-sqlite',
				heading: 'Des fichiers Markdown simples face à une base SQLite unique',
				paragraphs: [
					'Après le retrait de son créateur zadam, la communauté a repris le projet en juin 2025 sous le nom TriliumNext/Trilium (licence AGPL-3.0). L’outil conserve de vrais atouts : une arborescence infinie avec clonage de notes et mise en avant de branches (hoisting), un éditeur riche CKEditor 5, des attributs promus et du scripting JavaScript intégré.',
					'Cette souplesse repose sur un choix précis : toutes les notes HTML, les relations et les pièces jointes vivent dans une seule base SQLite appelée document.db. Cloner une note dans trois branches devient simple dans TriliumNext, mais vos textes restent coupés du reste de votre ordinateur. Impossible de modifier une note en direct dans VS Code ou Neovim, de suivre vos changements ligne par ligne dans Git ou de laisser un autre outil local lire le dossier. L’export crée une copie ponctuelle qu’il faut refaire après chaque modification.',
					'Dans Noura, chaque note, tâche, fiche de projet, entrée de calendrier, transcription et conversation IA vit en fichier Markdown ordinaire dans un seul dossier sur votre disque. Les fichiers inchangés restent identiques octet pour octet à l’ouverture et à la fermeture, et des identifiants stables survivent aux déplacements et renommages. Noura maintient bien un index SQLite pour la recherche, mais en dehors de l’espace de travail comme simple cache jetable : supprimez-le et l’application reconstruit exactement le même état depuis vos fichiers.',
				],
				diagram: {
					src: '/blog/diagrams/noura-vs-trilium-storage-fr.webp',
					alt: 'Comparatif entre le stockage SQLite HTML de TriliumNext et le dossier Markdown de Noura accompagné de son cache index.sqlite externe',
					caption: 'TriliumNext repose sur document.db et des scripts JavaScript. Noura range vos données en Markdown dans un dossier et garde index.sqlite dehors comme cache jetable.',
					width: 1840,
					height: 820,
				},
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque élément dans Noura correspond à un fichier ordinaire sur disque, facile à sauvegarder, versionner dans Git ou ouvrir dans un autre éditeur.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'interface-and-runtime',
				heading: 'Une application Rust épurée face à une interface Electron dense',
				paragraphs: [
					'TriliumNext tourne sur Electron et des composants web. Son interface privilégie la densité fonctionnelle : arborescence profonde à gauche, bandeaux d’attributs, onglets et panneaux de scripts. Ce cadre convient aux utilisateurs qui aiment ajuster du CSS et écrire des scripts serveur, mais l’écran paraît vite chargé pour écrire et planifier sa journée.',
					'Noura est compilé en Rust natif avec egui (via eframe) sur macOS, Windows et Linux. Le lancement est rapide, l’empreinte mémoire reste contenue par rapport à un moteur Chromium et l’écran laisse la place au contenu. Chaque fonction au-delà des fichiers et de l’éditeur Markdown est une extension WebAssembly activable dossier par dossier dans Réglages > Extensions : un dossier d’écriture reste sobre, sans barres de tâches ni panneaux superflus.',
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
				id: 'tasks-calendar-and-transcription',
				heading:
					'Tâches, Projets, Calendrier et transcription hors ligne prêts à l’emploi',
				paragraphs: [
					'TriliumNext propose une branche #calendarRoot pratique pour tenir des notes journalières (Day Notes). En dehors du journal quotidien, il n’offre ni gestionnaire de tâches natif, ni tableau de projets, ni transcription audio. Suivre des tâches demande d’assembler des modèles de notes, des attributs promus et des scripts JavaScript.',
					'Noura livre des extensions WebAssembly dédiées au travail quotidien directement dans l’application, toutes adossées aux fichiers Markdown de votre dossier :',
				],
				bullets: [
					'Tâches regroupe les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Toutes (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets organise le travail en vues Tableau (Board), Liste (List) et Fichiers (Files) reliées au même dossier.',
					'Calendrier affiche les vues mois, semaine et jour avec vos tâches datées, sans écrire de requête.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système et transcrivent hors ligne sur votre ordinateur, en écrivant des notes Markdown sans envoi vers un nuage.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Extension native Calendrier de Noura affichant les vues mensuelle et horaire avec les tâches datées du dossier',
					caption:
						'Noura Calendrier affiche vos tâches datées et votre horaire directement depuis le dossier Markdown grâce à une extension WebAssembly intégrée.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-basic-chat',
				heading: 'Des agents durables (Orbs) plutôt qu’un simple chat LLM',
				paragraphs: [
					'Dans beaucoup d’applications de notes, l’IA se résume encore à un panneau de chat qui résume la page ouverte. TriliumNext reste sur ce modèle : on peut connecter des fournisseurs LLM pour discuter, sans moteur d’agents autonome doté de mémoire structurée ni de contrôle fin des permissions.',
					'Les usages IA se déplacent vers des agents persistants qui tournent sur horaires ou sur événements. Beaucoup d’utilisateurs se partagent encore entre deux options malcommodes : maintenir eux-mêmes un démon local comme OpenClaw, ou confier leurs fichiers à une VM dans le nuage comme Claude Duet, Grok Bot, Meta Muse ou Manus. En 2026, Manus a dû effacer des mois de données utilisateurs lors du dénouement de son rachat par Meta, ce qui rappelle le risque de confier sa mémoire de travail à une machine virtuelle tierce.',
					'Noura intègre des agents durables directement dans votre dossier local avec les Orbs. Un Orb se définit en Markdown ordinaire, conserve sa mémoire persistante en Markdown dans votre espace et s’exécute à la demande, selon un horaire ou sur événement (par exemple dès qu’une transcription de réunion se termine).',
					'La sécurité repose sur le noyau Rust plutôt que sur la bonne volonté du modèle. Chaque Orb obéit à des autorisations signées par appareil (Grants) qui bornent ses dossiers, ses outils et ses hôtes réseau. Dès qu’une exécution lit une source externe non fiable (web, édition partagée ou sortie d’outil), Noura applique la règle de deux (Rule of Two) et met en pause tout appel sortant susceptible d’exfiltrer du texte de votre espace. Les Orbs fonctionnent avec vos propres clés API (BYOK), une connexion ChatGPT Plus/Pro ou des modèles locaux Ollama.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface IA et Orbs de Noura travaillant directement sur les fichiers Markdown locaux sous contrôle de permissions',
					caption:
						'Les Orbs lisent et mettent à jour votre dossier Markdown sur horaire ou déclencheur, avec mémoire en fichiers clairs, Grants signés et règle de deux.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'sync-licensing-and-mobile',
				heading: 'Synchronisation auto-hébergée, licence et mobilité',
				paragraphs: [
					'TriliumNext marque un vrai point avec son serveur Docker gratuit sous licence AGPL-3.0 et son interface web complète : un navigateur suffit pour retrouver son arbre de notes depuis n’importe quel poste. La contrepartie au quotidien vient du verrouillage de version entre client et serveur, qui oblige à mettre à jour les deux exactement ensemble pour synchroniser. Côté confidentialité, les notes stockées sur le serveur restent lisibles tant qu’elles ne sont pas marquées une par une comme protégées.',
					'Sur mobile, TriliumNext combine une interface web adaptée au téléphone et une application Android officielle basée sur Capacitor avec copie locale hors ligne. Cette application ne synchronise toutefois qu’à l’ouverture (pas de synchro en arrière-plan) et aucune application iOS officielle n’existe encore.',
					'Noura publie son application de bureau et son serveur officiel de synchronisation sous licence MIT. Vous pouvez travailler hors ligne sans compte, auto-héberger le serveur chiffré de bout en bout sur SQLite ou PostgreSQL gratuitement, ou choisir la synchronisation hébergée chiffrée : forfait Gratuit (100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois annuel ou 5 $/mois mensuel, 1 Go) ou Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go). Chaque octet est chiffré avant de quitter l’appareil. Noura est disponible nativement sur macOS, Windows et Linux ; les applications iOS et Android figurent sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs TriliumNext',
				paragraphs: [
					'Les deux outils sont libres, utilisables hors ligne et auto-hébergeables. Ils divergent sur la propriété des fichiers, les outils du quotidien, les agents autonomes et l’accès navigateur.',
				],
				table: {
					headers: ['Critère', 'Noura', 'TriliumNext'],
					rows: [
						[
							'Licence',
							'MIT (application de bureau et serveur de synchro)',
							'AGPL-3.0 (reprise communautaire depuis juin 2025)',
						],
						[
							'Format de stockage',
							'Fichiers Markdown dans un dossier ; cache SQLite externe jetable',
							'Base SQLite unique (document.db) contenant notes HTML et pièces jointes',
						],
						[
							'Éditeurs externes et Git',
							'Compatibilité directe ; fichiers inchangés identiques octet pour octet',
							'Pas d’édition directe sur disque ; exports ponctuels uniquement',
						],
						[
							'Interface et moteur',
							'Rust natif + egui ; mise en page calme et faible empreinte RAM',
							'Electron / web ; interface dense pensée pour les utilisateurs avancés',
						],
						[
							'Organisation des notes',
							'Dossiers classiques avec identifiants stables lors des déplacements',
							'Arborescence infinie, clonage de notes, hoisting et attributs promus',
						],
						[
							'Tâches et Projets',
							'Extensions natives Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes) et Projets (Tableau, Liste, Fichiers)',
							'Aucun gestionnaire natif ; modèles, attributs et scripts JS à monter soi-même',
						],
						[
							'Calendrier et journal',
							'Extension native Calendrier (mois, semaine, jour) reliée aux tâches datées',
							'Notes journalières #calendarRoot intégrées',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées',
							'Aucune fonction intégrée',
						],
						[
							'IA et agents durables',
							'Chat IA et Orbs intégrés (mémoire Markdown, déclencheurs, Grants, règle de deux ; BYOK, ChatGPT Plus/Pro ou Ollama)',
							'Chat LLM basique par fournisseur ; pas de moteur d’agents persistant intégré',
						],
						[
							'Synchronisation et chiffrement',
							'Serveur E2EE auto-hébergé MIT (SQLite/PostgreSQL) ou hébergé dès 0 $ (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus',
							'Serveur Docker gratuit + interface web ; versions client/serveur verrouillées ; chiffrement note par note',
						],
						[
							'Plateformes',
							'macOS, Windows, Linux (mobile sur la feuille de route)',
							'macOS, Windows, Linux, web auto-hébergé, Android Capacitor (sans synchro arrière-plan), pas d’app iOS officielle',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon de travailler',
				paragraphs: [
					'Gardez TriliumNext si vous comptez sur le clonage de notes dans un graphe profond, si l’accès depuis un navigateur via votre serveur Docker est indispensable au bureau, si vous aimez scripter vos vues en JavaScript sur SQLite ou si vous avez besoin aujourd’hui de son lecteur Android.',
					'Choisissez Noura si vous voulez de vrais fichiers Markdown exploitables avec Git et vos éditeurs habituels, une application Rust plus calme et légère, des modules Tâches, Projets, Calendrier et transcription hors ligne prêts sans bricolage, une synchronisation E2EE sous licence MIT et des agents Orbs qui travaillent sur votre dossier sous contrôle strict.',
					'Pour essayer sans risque, exportez une branche de TriliumNext en Markdown, ouvrez ce dossier dans Noura sur macOS, Windows ou Linux, puis activez uniquement les extensions utiles dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'TriliumNext range ses notes HTML dans une base SQLite (document.db) ; Noura garde des fichiers Markdown ordinaires dans un dossier et traite SQLite comme un cache jetable.',
			'Noura inclut d’emblée Tâches, Projets, Calendrier et la transcription de réunions hors ligne en Rust natif, sans monter de modèles ni de scripts JavaScript.',
			'Au lieu d’un simple chat ou d’une VM infonuagique, Noura intègre des agents Orbs directement sur votre dossier Markdown avec mémoire persistante, Grants signés et règle de deux.',
		],
		relatedLinks: [
			{
				label: 'SQLite comme cache jetable',
				href: '/fr/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Auto-héberger la synchronisation chiffrée',
				href: '/fr/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Noura vs Joplin',
				href: '/fr/blog/noura-vs-joplin/',
			},
		],
		faqs: [
			{
				question: 'Puis-je migrer mes notes de TriliumNext vers Noura ?',
				answer:
					'Oui. Exportez la racine ou une branche de TriliumNext au format Markdown (ZIP), décompressez le dossier sur votre disque et ouvrez-le directement dans Noura. Le texte et la hiérarchie des sous-dossiers suivent naturellement ; les scripts JavaScript, clones de notes et attributs promus propres à Trilium devront être transposés en dossiers, Tâches ou Orbs.',
			},
			{
				question:
					'Pourquoi Noura préfère-t-il des fichiers Markdown à une base SQLite comme TriliumNext ?',
				answer:
					'Garder la source de vérité en fichiers Markdown rend vos notes lisibles dans n’importe quel éditeur, faciles à suivre dans Git et directement accessibles à vos scripts ou agents locaux. Noura emploie SQLite uniquement comme cache d’indexation jetable hors du dossier.',
			},
			{
				question:
					'Comment la synchronisation de Noura se compare-t-elle au serveur Docker de TriliumNext ?',
				answer:
					'TriliumNext propose un serveur Docker gratuit accompagné d’une interface web, mais impose des versions client/serveur strictement identiques et laisse les notes ordinaires non chiffrées sur le serveur. Noura offre un serveur MIT auto-hébergeable (SQLite ou PostgreSQL) et des forfaits hébergés dès 0 $ (100 Mo), tous chiffrés de bout en bout avant de quitter votre poste.',
			},
			{
				question:
					'Quelle différence entre les Orbs de Noura, le chat LLM de TriliumNext et un agent cloud comme Manus ?',
				answer:
					'Un panneau de chat n’agit que quand vous écrivez, tandis qu’un agent sur VM hébergée garde vos fichiers chez un tiers (comme on l’a vu en 2026 quand Manus a dû effacer des mois de données lors du dénouement de son rachat par Meta). Les Orbs tournent sur horaires et événements directement sur votre dossier local, avec mémoire en Markdown, Grants signés et règle de deux.',
			},
			{
				question: 'Où en sont Noura et TriliumNext sur mobile ?',
				answer:
					'TriliumNext propose une interface web mobile auto-hébergée et une application Android Capacitor sans synchronisation en arrière-plan, sans application iOS officielle. Noura est disponible nativement sur macOS, Windows et Linux, et les applications iOS et Android suivent sur la feuille de route.',
			},
		],
	},
	es: {
		slug: 'noura-vs-trilium',
		title:
			'Noura vs. TriliumNext: archivos Markdown simples, tareas y Orbs fuera de SQLite',
		metaTitle: 'Noura vs. TriliumNext: Markdown, tareas y Orbs | Noura',
		description:
			'Compara Noura y TriliumNext en archivos Markdown frente a SQLite, interfaz nativa en Rust, Tareas, Calendario, sincronización MIT cifrada y agentes Orbs.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '8 min de lectura',
		author: 'Equipo de Noura',
		lead: 'TriliumNext destaca al construir wikis personales profundos dentro de una base de datos SQLite autoalojada. Noura toma un camino distinto: archivos Markdown simples en una carpeta en disco, interfaz nativa en Rust, Tareas, Proyectos, Calendario, transcripción sin conexión y agentes persistentes llamados Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-trilium.webp',
			alt: 'Comparativa de Noura y TriliumNext mostrando archivos Markdown simples junto a un árbol de notas en SQLite',
			caption:
				'Noura guarda notas, tareas, proyectos, calendario y memoria de agentes como archivos Markdown comunes, mientras TriliumNext mantiene todo su árbol de notas en SQLite.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'storage-files-vs-sqlite',
				heading: 'Archivos Markdown simples frente a una sola base SQLite',
				paragraphs: [
					'Cuando su creador original zadam dio un paso al costado, la comunidad tomó el desarrollo en junio de 2025 bajo TriliumNext/Trilium (AGPL-3.0). Hay buenas razones para quedarse en TriliumNext: un árbol infinito de notas con clonación y enfoque de subárbol (hoisting), edición enriquecida con CKEditor 5, atributos promovidos y scripting en JavaScript integrado.',
					'Esas funciones de grafo dependen de guardar cada nota, cuerpo HTML, relación y adjunto en un solo archivo SQLite llamado document.db. Esa decisión facilita clonar una nota bajo tres carpetas padre dentro de TriliumNext, pero desconecta esas mismas notas del resto de tu computadora. No puedes editar notas en vivo en VS Code o Neovim, seguir cambios línea por línea en Git ni dejar que otra herramienta local lea la carpeta directamente. Exportar crea una foto puntual que debes repetir tras cada cambio.',
					'En Noura, cada nota, tarea, ficha de proyecto, entrada de calendario, transcripción y conversación de IA vive como un archivo Markdown común dentro de una carpeta en tu disco. Los archivos sin cambios permanecen idénticos byte por byte al abrirse y cerrarse, y los IDs estables de objeto se conservan cuando mueves o renombras un archivo desde Noura o el explorador de archivos. Noura mantiene un índice de búsqueda SQLite local estrictamente fuera del espacio de trabajo como caché desechable: bórralo y Noura reconstruye el mismo estado desde tus archivos.',
				],
				diagram: {
					src: '/blog/diagrams/noura-vs-trilium-storage-es.webp',
					alt: 'Comparación entre TriliumNext guardando notas HTML y scripts en document.db frente a Noura guardando Markdown simple con una caché externa reconstruible index.sqlite',
					caption:
						'TriliumNext gira en torno a document.db y scripts JS propios. Noura guarda Markdown común en tu carpeta y mantiene index.sqlite fuera como caché desechable.',
					width: 1840,
					height: 820,
				},
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando carpetas Markdown simples junto a una nota abierta en el editor nativo en Rust',
					caption:
						'Cada elemento en Noura corresponde a un archivo común en disco que puedes respaldar, versionar en Git o abrir en otro editor en cualquier momento.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'interface-and-runtime',
				heading: 'Una app nativa tranquila en Rust frente a un árbol denso en Electron',
				paragraphs: [
					'TriliumNext corre sobre Electron y tecnologías web. Su interfaz prioriza controles densos para usuarios avanzados: árboles multinivel a la izquierda, barras de atributos, pestañas y paneles de scripts. Si disfrutas ajustando temas CSS y escribiendo scripts de backend, esa densidad rinde frutos. Para escribir y planificar cada día, la pantalla suele sentirse cargada.',
					'Noura está escrito de forma nativa en Rust con egui (mediante eframe) para macOS, Windows y Linux. Arranca rápido, mantiene bajo el consumo de memoria frente a un entorno de escritorio basado en Chromium y abre sobre una superficie de escritura limpia con buen espacio. Cada función fuera del árbol de archivos y el editor Markdown es un plugin WebAssembly que puedes activar o desactivar por carpeta en Ajustes > Complementos, así una carpeta de escritura nunca carga barras de tareas ni paneles de agentes que no necesita.',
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
				id: 'tasks-calendar-and-transcription',
				heading:
					'Tareas, Proyectos, Calendario y transcripción de reuniones sin conexión integrados',
				paragraphs: [
					'TriliumNext incluye un árbol #calendarRoot práctico para notas diarias, útil para registros del día. Más allá de eso, no cuenta con gestor oficial de tareas, tablero de proyectos ni transcripción de audio. Convertirlo en un gestor de pendientes exige armar plantillas, atributos promovidos y widgets propios en JavaScript.',
					'Noura incluye plugins WebAssembly para el trabajo diario junto a tus notas, todos guardando archivos Markdown simples en tu carpeta:',
				],
				bullets: [
					'Tareas ofrece las vistas Hoy, Próximos 7 días, Todas y Mis listas con fechas límite, prioridades y enlaces directos a notas relacionadas.',
					'Proyectos organiza el trabajo de varios pasos en vistas Tablero, Lista y Archivos respaldadas por tu carpeta del espacio.',
					'Calendario muestra agendas mensuales, semanales y diarias junto a tus tareas con fecha, sin escribir consultas a medida.',
					'Dictado y Transcripción de reuniones capturan micrófono o audio del sistema y transcriben sin conexión en tu computadora, escribiendo notas Markdown limpias sin subir nada a la nube.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Plugin nativo Calendario de Noura mostrando vistas mensual y de agenda junto a las tareas con fecha del espacio',
					caption:
						'Calendario de Noura toma tareas con fecha y entradas de agenda directamente de tu carpeta Markdown mediante un plugin WebAssembly integrado.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-basic-chat',
				heading: 'Agentes persistentes del espacio (Orbs) frente a un chat básico con LLM',
				paragraphs: [
					'La IA dentro de las apps de notas solía limitarse a una barra lateral que resumía la página abierta. TriliumNext sigue en esa línea: puedes conectar extensiones básicas de chat con proveedores LLM, mientras cualquier flujo recurrente, memoria o control de permisos queda en manos de scripts manuales.',
					'El trabajo con agentes se ha movido hacia agentes persistentes que actúan según horarios y eventos. Hoy mucha gente se divide entre dos extremos incómodos: mantener un demonio local casero como OpenClaw en su equipo, o entregar archivos y credenciales a máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus. En 2026, Manus tuvo que borrar meses de datos de usuarios durante el cierre de su adquisición por Meta, mostrando qué pasa cuando la memoria y los archivos del agente viven en la máquina virtual de un proveedor.',
					'Noura integra agentes persistentes directamente en tu espacio local a través de Orbs. Un Orb se define como un archivo Markdown simple con instrucciones, conserva su memoria persistente en Markdown dentro de tu carpeta y corre bajo demanda, por horario o cuando ocurre un evento en el espacio (como terminar la transcripción de una reunión).',
					'La seguridad vive en el entorno Rust en lugar de confiar en que el modelo rechace prompts maliciosos. Cada Orb corre bajo permisos firmados por dispositivo (Grants) que limitan qué carpetas, herramientas y hosts de red puede tocar. Cuando una ejecución lee entrada no confiable de la web, una edición compartida o la respuesta de una herramienta, Noura aplica la Regla de dos y se pausa antes de que llamadas salientes puedan sacar texto del espacio de trabajo. Los Orbs funcionan con tus propias claves de API (BYOK), inicio de sesión de ChatGPT Plus/Pro o modelos locales de Ollama.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat de IA y Orbs de Noura trabajando directamente sobre archivos Markdown locales con permisos acotados',
					caption:
						'Los Orbs leen y actualizan tu espacio Markdown por horario o disparadores, guardando memoria persistente en archivos simples bajo permisos firmados y controles de la Regla de dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'sync-licensing-and-mobile',
				heading: 'Sincronización autoalojada, licencia y soporte móvil',
				paragraphs: [
					'TriliumNext merece crédito por su servidor Docker autoalojado gratuito y su interfaz web completa bajo AGPL-3.0. Apuntas un navegador a tu servidor y editas todo tu árbol de notas desde cualquier equipo. La principal fricción operativa es el bloqueo estricto de versiones entre cliente y servidor: cuando actualizas el servidor, los clientes de escritorio deben igualar exactamente la versión para volver a sincronizar. Además, las notas en el servidor siguen siendo legibles para el host salvo que las marques una por una como notas protegidas.',
					'En teléfonos, TriliumNext ofrece una interfaz web móvil adaptable contra tu servidor autoalojado y una app oficial de Android con Capacitor y base local sin conexión. La app de Android solo sincroniza mientras está abierta (sin sincronización en segundo plano) y todavía no hay app oficial para iOS.',
					'Noura publica tanto su app de escritorio como su servidor oficial de sincronización bajo licencia MIT. Puedes trabajar sin conexión indefinidamente sin cuenta, autoalojar el servidor cifrado de extremo a extremo en SQLite o PostgreSQL por $0, o elegir sincronización cifrada alojada: Gratuito (100 MB, 1 espacio, hasta 4 miembros), Standard ($4/mes anual o $5 mensual, 1 GB) o Plus ($8/mes anual o $10 mensual, 10 GB). Como todos los bytes sincronizados se cifran antes de salir de tu dispositivo, el servidor nunca ve notas en texto plano. Hoy Noura está disponible de forma nativa en macOS, Windows y Linux; las apps de iOS y Android siguen en la hoja de ruta.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa cara a cara: Noura vs. TriliumNext',
				paragraphs: [
					'Ambas herramientas son de código abierto, funcionan sin conexión y se pueden autoalojar gratis. Se diferencian en la propiedad de los archivos, las herramientas diarias incluidas, la automatización con agentes y el acceso desde navegador.',
				],
				table: {
					headers: ['Capacidad', 'Noura', 'TriliumNext'],
					rows: [
						[
							'Licencia',
							'MIT (app de escritorio y servidor de sincronización)',
							'AGPL-3.0 (continuación comunitaria desde junio de 2025)',
						],
						[
							'Formato de almacenamiento',
							'Archivos Markdown simples en una carpeta; caché SQLite externa desechable',
							'Una sola base de datos SQLite (document.db) con notas HTML y adjuntos',
						],
						[
							'Editores externos y Git',
							'Compatibilidad directa en vivo; archivos sin cambios idénticos byte por byte',
							'Sin edición directa en carpeta; requiere instantáneas exportadas',
						],
						[
							'Interfaz de escritorio y motor',
							'Rust nativo + egui; diseño tranquilo y bajo consumo de memoria',
							'Electron / entorno web; árbol denso y paneles de atributos para usuarios avanzados',
						],
						[
							'Estructura de notas',
							'Carpetas estándar con IDs estables que sobreviven a movimientos y renombrados',
							'Árbol infinito con clonación de notas, hoisting y atributos promovidos',
						],
						[
							'Tareas y Proyectos',
							'Tareas integradas (Hoy, Próximos 7 días, Todas, Mis listas) y Proyectos (Tablero, Lista, Archivos)',
							'Sin gestor de tareas nativo; requiere plantillas, atributos y scripts JS',
						],
						[
							'Calendario y notas diarias',
							'Calendario integrado (mes, semana, día) vinculado a tareas con fecha',
							'Jerarquía integrada de notas diarias #calendarRoot',
						],
						[
							'Voz y transcripción',
							'Plugins integrados de Dictado y Transcripción de reuniones sin conexión',
							'Ninguno integrado',
						],
						[
							'IA y agentes persistentes',
							'Chat de IA y Orbs integrados (memoria Markdown, disparadores, Grants, Regla de dos; BYOK, ChatGPT Plus/Pro u Ollama)',
							'Extensiones básicas de chat con proveedores LLM; sin entorno integrado de agentes persistentes',
						],
						[
							'Sincronización y cifrado',
							'Servidor E2EE autoalojado MIT (SQLite/PostgreSQL) o alojado desde $0 Gratuito (100 MB), $4/mes anual Standard, $8/mes anual Plus',
							'Servidor Docker gratuito + interfaz web; cliente y servidor con versión bloqueada; cifrado protegido nota por nota',
						],
						[
							'Plataformas',
							'macOS, Windows, Linux (móvil en la hoja de ruta)',
							'macOS, Windows, Linux, web autoalojada, Android Capacitor (sin sincronización en segundo plano), sin app oficial de iOS',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Cuál encaja con tu forma de trabajar',
				paragraphs: [
					'Quédate en TriliumNext si dependes de la clonación de notas dentro de un grafo profundo, necesitas abrir una interfaz web autoalojada desde equipos corporativos restringidos, disfrutas escribiendo widgets en JavaScript sobre un árbol SQLite o buscas hoy mismo un visor en Android conectado a tu servidor Docker.',
					'Elige Noura si quieres archivos Markdown simples en disco compatibles con Git y otros editores, una app nativa en Rust más tranquila, Tareas, Proyectos, Calendario y transcripción local sin conexión listos sin escribir scripts, sincronización E2EE bajo licencia MIT y agentes Orbs persistentes con memoria local y controles estrictos de salida.',
					'Para probar Noura junto a tu sistema actual, exporta una rama de TriliumNext como Markdown, abre esa carpeta en Noura para macOS, Windows o Linux y activa solo los plugins que necesites en Ajustes > Complementos.',
				],
			},
		],
		takeaways: [
			'TriliumNext guarda notas HTML dentro de una base SQLite (document.db); Noura conserva archivos Markdown simples en una carpeta normal y trata a SQLite estrictamente como una caché reconstruible.',
			'Noura incluye Tareas, Proyectos, Calendario y Transcripción de reuniones sin conexión en Rust nativo desde el inicio, sin plantillas a medida ni scripts JavaScript.',
			'Noura integra Orbs directamente sobre tu carpeta Markdown con memoria persistente, disparadores, permisos firmados y controles de la Regla de dos, en lugar de chats básicos o máquinas virtuales en la nube.',
		],
		relatedLinks: [
			{
				label: 'SQLite como caché desechable',
				href: '/es/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Autoalojar sincronización Markdown cifrada',
				href: '/es/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Noura vs. Joplin',
				href: '/es/blog/noura-vs-joplin/',
			},
		],
		faqs: [
			{
				question: '¿Puedo migrar mis notas de TriliumNext a Noura?',
				answer:
					'Sí. En TriliumNext, exporta tu nota raíz o la rama elegida como Markdown (ZIP), descomprime la carpeta en tu disco y ábrela directamente en Noura. El texto estándar y la jerarquía de subcarpetas pasan de forma limpia; los scripts JavaScript, clones de notas y atributos promovidos propios de Trilium deberán adaptarse a carpetas, Tareas u Orbs en Noura.',
			},
			{
				question:
					'¿Por qué Noura usa archivos Markdown simples en lugar de una sola base SQLite como TriliumNext?',
				answer:
					'Guardar los datos canónicos en archivos Markdown comunes garantiza que tus notas sigan siendo legibles en cualquier editor de texto, generen diffs limpios en Git y funcionen directo con scripts locales o herramientas externas de IA. Noura igual usa SQLite internamente para búsqueda rápida de texto completo, pero estrictamente como caché desechable fuera de tu carpeta.',
			},
			{
				question:
					'¿Cómo se compara la sincronización de Noura con el autoalojamiento Docker de TriliumNext?',
				answer:
					'TriliumNext ofrece un servidor Docker gratuito con interfaz web completa, pero exige versiones idénticas entre cliente y servidor y deja sin cifrar en el servidor las notas no marcadas como protegidas. Noura ofrece un servidor autoalojado bajo licencia MIT (SQLite o PostgreSQL) y planes alojados opcionales desde $0 (100 MB), todo cifrado de extremo a extremo antes de que los bytes salgan de tu dispositivo.',
			},
			{
				question:
					'¿En qué se diferencian los Orbs de Noura del chat LLM en TriliumNext o de agentes en la nube como Manus?',
				answer:
					'Las barras de chat básicas solo responden cuando les escribes, mientras que los agentes en VM en la nube guardan tus archivos e historial en servidores del proveedor (Manus tuvo que borrar meses de datos durante el cierre de su adquisición por Meta en 2026). Los Orbs de Noura corren por horarios y disparadores directo sobre tu carpeta Markdown local, guardando su memoria en archivos simples bajo permisos firmados y controles salientes de la Regla de dos.',
			},
			{
				question: '¿Cómo se comparan Noura y TriliumNext en dispositivos móviles?',
				answer:
					'TriliumNext ofrece una interfaz web móvil autoalojada y una app Android con Capacitor (sin sincronización en segundo plano), sin app oficial de iOS. Noura ofrece actualmente compilaciones nativas de escritorio para macOS, Windows y Linux, con aplicaciones para iOS y Android previstas en la hoja de ruta.',
			},
		],
	},
};
