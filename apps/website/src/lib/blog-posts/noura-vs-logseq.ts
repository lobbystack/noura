import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-logseq',
		title: 'Noura vs. Logseq: Plain Markdown files vs. a SQLite database',
		metaTitle: 'Noura vs. Logseq: Markdown Files vs. SQLite DB | Noura',
		description:
			'Compare Noura and Logseq after the 2026 SQLite DB shift: plain Markdown folders, Rust desktop speed, built-in Tasks and Calendar, and local Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'On July 13, 2026, Logseq shipped its SQLite-backed Logseq 2.0 Beta and moved plain-Markdown Logseq OG into maintenance mode. If you chose Logseq so your notes would live as ordinary text files, that split undercuts the main reason you picked it. Noura keeps plain Markdown files canonical in one folder, treats SQLite strictly as a disposable cache, and pairs a native Rust app with built-in Tasks, Projects, Calendar, offline transcription, and persistent Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-logseq.webp',
			alt: 'Side-by-side comparison of Noura plain Markdown folder architecture and Logseq SQLite database storage',
			caption:
				'Logseq 2.0 moved canonical state into a SQLite database, while Noura keeps plain Markdown files on disk and uses SQLite only as a rebuildable cache.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'july-2026-sqlite-shift',
				heading: 'What changed when Logseq moved to SQLite in 2026',
				paragraphs: [
					'For years, Logseq stood out among open-source note apps because it stored every journal entry and page as a plain Markdown or Org-mode file. You could commit a graph to Git, sync it with Syncthing or iCloud, search it with ripgrep, and open any note in Neovim or VS Code.',
					'That changed on July 13, 2026, when Logseq released its Logseq 2.0 Beta built around a local SQLite database and moved the original file-based app (Logseq OG) into maintenance mode. Logseq OG still receives security fixes and Electron updates, while all new feature work now goes to the database version.',
					'Moving the canonical store into SQLite unlocks typed properties, tags-as-classes, and faster structured queries inside Logseq. It also breaks the plain-file guarantees many people came for. Syncing a live binary SQLite file over Syncthing, Git, or iCloud risks lock conflicts and database corruption, and plenty of users do not want years of notes trapped inside one binary file. Logseq added Markdown Mirror to project database graphs back to disk, yet Markdown Mirror runs as a one-way export: external edits get overwritten by the database, and large graphs hit lag and CPU spikes while mirroring. Legacy Markdown plugins broke during the DB rewrite too, wearing down users who had already sat through years of beta releases.',
					'Noura takes the opposite rule. Every note, task, project, calendar item, meeting transcript, and AI chat lives as an ordinary Markdown or workspace file inside one folder on your computer. Noura still uses SQLite locally (index.sqlite) for instant full-text search and filtered views, and treats that file purely as a disposable cache outside your canonical state. Delete index.sqlite at any time and Noura rebuilds the exact same workspace from disk. Unchanged files remain byte-for-byte identical, and external edits from Git, Syncthing, or another editor reconcile cleanly through BLAKE3 revision checks.',
				],
				diagram: {
					src: '/blog/diagrams/noura-vs-logseq-sqlite-shift-en.webp',
					alt: 'Flow comparison between Logseq 2.0 DB mode with a one-way Markdown Mirror versus Noura with canonical Markdown files and a disposable index.sqlite cache',
					caption: 'In Logseq 2.0 DB mode, graph.sqlite owns the data and overwrites edits to the Markdown Mirror. In Noura, disk files win and index.sqlite only caches search.',
					width: 1840,
					height: 860,
				},
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop app showing a plain Markdown workspace folder beside an open note',
					caption:
						'In Noura, the folder on disk is always the source of truth. SQLite is only a local search cache that rebuilds from your files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'documents-and-workflows-vs-outliner',
				heading: 'Full documents and built-in workflows vs. a bullet outliner',
				paragraphs: [
					'Logseq shines when your thinking fits nested bullet points. Daily journals, fast block zooming, block references, and Datalog queries make quick capture and linked research logs feel natural. In DB mode, typed classes and property inheritance push that structured outliner model even further.',
					'Friction shows up once a workspace has to hold real documents and day-to-day execution. Writing a client proposal, technical spec, or long article inside indented bullets feels cramped, and sharing clean Markdown with someone outside Logseq often requires stripping out block markers and query syntax.',
					'Noura starts from normal documents in a native WYSIWYG Markdown editor, then adds everyday workflows through eight first-party WebAssembly plugins you can turn on or off per folder. Tasks ships with dedicated Today, Next 7 days, All, and My lists views. Projects gives you Board, List, and Files views over the same folder. Calendar renders month, week, and day grids with dated tasks right beside events. Dictation and Meeting Transcription run locally on your machine with no cloud audio upload, writing clean transcripts straight into your workspace folder. Logseq has no built-in offline meeting transcription and relies on inline TODO markers and custom queries for task management.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura desktop app displaying the built-in Tasks plugin with Today, Next 7 days, All, and My lists views',
					caption:
						'Tasks, Projects, Calendar, Dictation, and Meeting Transcription ship as optional WebAssembly plugins backed by plain Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'rust-speed-and-calmer-ui',
				heading: 'Native Rust speed, calmer UI, and MIT sync',
				paragraphs: [
					'Logseq runs on Electron and ClojureScript, carrying a Chromium browser process underneath the app. On large graphs, cold starts, memory usage, and plugin loading add up, and the interface packs graph controls, query blocks, and sidebar panels into a dense screen.',
					'Noura is a native desktop binary written in Rust with egui and eframe for macOS, Windows, and Linux. Startup stays quick, RAM usage stays low, and each screen keeps only what the current task needs. Turn off every workflow plugin on a writing folder and Noura behaves like a quiet, fast Markdown editor.',
					'Licensing and sync diverge too. Logseq is open source under AGPL-3.0, and its official Logseq Sync requires a paid backer tier while file-based sync tools break on SQLite DB graphs. Noura releases both the desktop application and the official end-to-end encrypted sync server under the MIT license. Local use works offline forever with no account. If you want hosted E2EE sync, Noura starts with a Free tier (100 MB, 1 workspace, up to 4 members), followed by Standard at $4/month billed yearly ($5 monthly, 1 GB, up to 20 members) and Plus at $8/month billed yearly ($10 monthly, 10 GB, 10 workspaces, up to 20 members). Teams and developers who prefer zero subscription cost can self-host the official MIT sync server on SQLite or PostgreSQL.',
				],
			},
			{
				id: 'long-running-agents-and-orbs',
				heading: 'Built-in long-running agents (Orbs)',
				paragraphs: [
					'By late 2026, AI inside a workspace means persistent, long-running agents that wake up on schedules or events, remember context across weeks, and update real work on their own. Locally, tools like OpenClaw showed how useful persistent agents become when they run continuously on your own machine. In the cloud, services such as Claude Duet, Grok Bot, Meta Muse, and Manus put long-running agents inside hosted virtual machines.',
					'Hosted agent VMs carry an obvious ownership risk. During its 2026 unwind into Meta, Manus had to wipe months of user data from its cloud workspaces. When an agent’s instructions, schedules, and accumulated memory sit on someone else’s server, a corporate transition or shutdown erases the routines you built.',
					'Noura builds long-running agents directly into the local workspace as Orbs. Each Orb is defined by plain Markdown instructions and keeps persistent Markdown memory inside your workspace folder, right next to your notes, tasks, and transcripts. Orbs run on demand, on schedules, or on workspace events such as a finished meeting transcript. Because prompt wording never stops prompt injection, Noura enforces boundaries in the Rust kernel: scoped Grants limit which folders, tools, and hosts an Orb can reach, and Rule of Two taint tracking pauses risky outbound calls whenever a run combines private files with untrusted external input. You choose the model backend, using your own API keys (BYOK), ChatGPT Plus or Pro, or local Ollama.',
					'Logseq has no native persistent agent runtime. Pointing an external local agent at a Logseq 2.0 DB graph runs straight into the SQLite wall, since Markdown Mirror is read-only and overwrites changes written back to disk.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface operating on plain Markdown files under permission controls',
					caption:
						'Orbs store their instructions and persistent memory as plain Markdown in your folder, guarded by scoped Grants and Rule of Two runtime checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'side-by-side-comparison',
				heading: 'Noura vs. Logseq at a glance',
				paragraphs: [
					'As of December 2026, both Logseq branches remain active in different ways: Logseq 2.0 DB gets new features on SQLite, while Logseq OG stays in maintenance mode on Markdown and Org files.',
				],
				table: {
					headers: ['Dimension', 'Noura', 'Logseq (2.0 DB and OG)'],
					rows: [
						[
							'Canonical storage',
							'Plain Markdown and ordinary files in one folder; SQLite is a disposable cache',
							'2.0 DB: local SQLite database; OG: Markdown or Org files (maintenance only)',
						],
						[
							'External editors and Git',
							'Full two-way editing with VS Code, Neovim, Git, and BLAKE3 revision checks',
							'2.0 DB: Markdown Mirror is one-way; OG: direct file edits supported',
						],
						[
							'Writing model',
							'Document-first WYSIWYG Markdown editor with clean standard files',
							'Strict block-based bullet outliner centered on daily journals',
						],
						[
							'Tasks, Projects, Calendar',
							'Built-in Wasm plugins: Tasks (Today, Next 7 days, All, My lists), Projects (Board, List, Files), Calendar (month/week/day)',
							'Inline TODO states, scheduled dates, and custom Datalog queries',
						],
						[
							'Dictation and transcription',
							'Built-in local on-device Dictation and Meeting Transcription plugins',
							'Not built in; requires external tools or community workarounds',
						],
						[
							'Persistent AI agents',
							'Built-in Orbs with Markdown memory, schedules, Grants, and Rule of Two (BYOK, ChatGPT Plus/Pro, Ollama)',
							'No built-in persistent agent runtime; community AI plugins only',
						],
						[
							'Desktop engine',
							'Native Rust + egui (macOS, Windows, Linux)',
							'Electron + ClojureScript (macOS, Windows, Linux)',
						],
						[
							'Plugin system',
							'Sandboxed Wasmtime WebAssembly plugins (Rust or TypeScript SDK); built-in features use the same boundary',
							'JavaScript plugins; many legacy Markdown plugins broke in 2.0 DB',
						],
						[
							'Open-source license',
							'MIT (both desktop client and official sync server)',
							'AGPL-3.0 (desktop app)',
						],
						[
							'Sync and pricing',
							'Free hosted E2EE (100 MB, 4 members), Standard $4/mo yr ($5 mo), Plus $8/mo yr ($10 mo), or $0 MIT self-hosted server',
							'Logseq Sync requires paid backer tier; Syncthing/Git unsafe on 2.0 DB SQLite files',
						],
						[
							'Mobile apps',
							'Planned on the roadmap (desktop ships today)',
							'iOS and Android apps available',
						],
					],
				},
			},
			{
				id: 'when-logseq-still-fits',
				heading: 'When Logseq is still the better choice',
				paragraphs: [
					'Switching workspaces takes effort, so be honest about which parts of Logseq you actually rely on.',
				],
				bullets: [
					'Logseq 2.0 DB fits best if your workflow relies on block-level outlining, typed classes with property inheritance, and Datalog queries, and you are fine with SQLite as your primary store.',
					'Logseq OG still makes sense if you use Org-mode or classic bullet journals in plain files and can live with a frozen maintenance-only build.',
					'Mobile editing today favors Logseq, which already ships iOS and Android apps while Noura runs natively on macOS, Windows, and Linux with mobile planned.',
					'Noura fits better if plain Markdown files must stay canonical, you write full documents beside native Tasks, Projects, Calendar, and offline transcription, and you want persistent Orbs running safely on the same folder.',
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
				id: 'moving-your-markdown-notes',
				heading: 'Try Noura on a copy of your Logseq folder',
				paragraphs: [
					'If you are coming from Logseq OG, copy your pages and journals folders into a new directory and open that folder in Noura. Noura reads standard Markdown directly without importing your notes into a database, and unchanged notes stay byte-for-byte identical. If you are on Logseq 2.0 DB, export or generate a Markdown Mirror snapshot into a fresh folder and open it in Noura.',
					'Download Noura free under the MIT license for macOS, Windows, or Linux, toggle Tasks, Projects, Calendar, Transcription, or AI in Settings > Plugins, and keep every file readable outside the app forever.',
				],
			},
		],
		takeaways: [
			'Logseq 2.0 Beta (July 13, 2026) made SQLite the canonical store and put plain-Markdown Logseq OG in maintenance mode; Noura keeps plain Markdown canonical and treats SQLite strictly as a disposable cache.',
			'Noura pairs a native Rust desktop editor with built-in WebAssembly plugins for Tasks, Projects, Calendar, and offline Dictation and Meeting Transcription.',
			'Noura Orbs bring persistent, scheduled agents with Markdown memory, scoped Grants, and Rule of Two safety checks straight to your local folder.',
		],
		relatedLinks: [
			{
				label: 'Top 7 Logseq alternatives in 2026',
				href: '/blog/best-logseq-alternatives/',
			},
			{
				label: 'SQLite as a disposable cache',
				href: '/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Sandboxing AI agents with the Rule of Two',
				href: '/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
			{ label: 'Explore Orbs', href: '/product/orbs/' },
		],
		faqs: [
			{
				question: 'What happened to plain Markdown files in Logseq 2.0?',
				answer:
					'On July 13, 2026, Logseq launched its SQLite-backed Logseq 2.0 Beta as the main product line and moved plain-Markdown Logseq OG to maintenance-only mode with security fixes and no new features. Logseq DB offers Markdown Mirror, which writes a one-way read-only projection to disk that overwrites external edits.',
			},
			{
				question: 'How does Noura use SQLite differently from Logseq DB?',
				answer:
					'In Logseq 2.0 DB, SQLite holds your canonical graph. In Noura, plain Markdown and workspace files on disk hold all durable state, and index.sqlite is a strictly local, disposable search cache outside your files. You can delete index.sqlite at any time and Noura rebuilds the exact same state from your folder.',
			},
			{
				question: 'Can I open my existing Logseq Markdown files in Noura?',
				answer:
					'Yes. Copy your Logseq OG pages and journals folders (or a Markdown export from Logseq DB) into a test folder and open it in Noura. Noura reads standard Markdown directly and keeps unchanged files byte-for-byte identical. Logseq-specific Datalog query blocks stay as plain text until you replace them with Noura views.',
			},
			{
				question:
					'How do Noura Orbs compare to cloud agents or running OpenClaw on my notes?',
				answer:
					'Cloud agents like Claude Duet, Grok Bot, Meta Muse, and Manus keep agent memory and routines on hosted VMs, which carries vendor risk as seen during Manus’s 2026 data wipe. Noura Orbs keep instructions and persistent memory as plain Markdown in your own folder, with kernel-enforced Grants and Rule of Two taint checks built into the desktop app.',
			},
			{
				question: 'Does Noura have mobile apps like Logseq?',
				answer:
					'Not yet. Noura currently ships native Rust desktop apps for macOS, Windows, and Linux. Mobile clients are on the roadmap and will share the UI-free app-core Rust crate.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-logseq',
		title: 'Noura vs Logseq : fichiers Markdown simples ou base SQLite',
		metaTitle: 'Noura vs Logseq : fichiers Markdown ou base SQLite | Noura',
		description:
			'Comparez Noura et Logseq après le virage SQLite de 2026 : dossiers Markdown simples, vitesse Rust, Tâches et Calendrier intégrés, et Orbs locaux.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Le 13 juillet 2026, Logseq a lancé la bêta de Logseq 2.0 adossée à SQLite et placé la version Markdown d’origine (Logseq OG) en maintenance seulement. Si vous aviez choisi Logseq pour garder vos notes sous forme de fichiers texte ordinaires, cette séparation remet en cause la raison même de votre choix. Noura garde vos fichiers Markdown comme source unique dans un dossier, traite SQLite strictement comme un cache jetable et réunit dans une application Rust native Tâches, Projets, Calendrier, transcription hors ligne et Orbs persistants.',
		heroVisual: {
			src: '/blog/noura-vs-logseq.webp',
			alt: 'Comparaison entre le dossier Markdown simple de Noura et la base de données SQLite de Logseq',
			caption:
				'Logseq 2.0 a déplacé l’état canonique dans une base SQLite, alors que Noura laisse les fichiers Markdown sur disque et n’emploie SQLite que comme cache jetable.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'july-2026-sqlite-shift',
				heading: 'Ce qui a changé avec le passage de Logseq à SQLite en 2026',
				paragraphs: [
					'Pendant des années, Logseq s’est démarqué parmi les outils de notes libres parce que chaque journal quotidien et chaque page restait un simple fichier Markdown ou Org-mode. On pouvait suivre un graphe dans Git, le synchroniser avec Syncthing ou iCloud, le fouiller avec ripgrep et l’éditer dans Neovim ou VS Code.',
					'Le 13 juillet 2026, Logseq a publié Logseq 2.0 Beta autour d’une base SQLite locale et basculé l’application d’origine (Logseq OG) en maintenance uniquement. Logseq OG reçoit encore des correctifs de sécurité et des mises à jour Electron, mais toutes les nouvelles fonctions vont désormais à la version base de données.',
					'Placer la source de vérité dans SQLite permet des propriétés typées, des étiquettes utilisées comme classes et des requêtes structurées rapides. En contrepartie, cela rompt le contrat des fichiers simples. Synchroniser un fichier SQLite actif avec Syncthing, Git ou iCloud expose aux conflits de verrous et à la corruption d’un fichier unique, et beaucoup d’utilisateurs refusent d’enfermer des années de notes dans une seule base binaire. Logseq a ajouté Markdown Mirror pour projeter le graphe sur disque, mais cette projection reste à sens unique : toute modification externe est écrasée par la base, et les gros graphes subissent des latences et des pics CPU. Les anciens modules Markdown ont aussi cassé lors du passage au mode DB, après des années de versions bêta.',
					'Noura suit la règle inverse. Chaque note, tâche, projet, entrée de calendrier, transcription de réunion et conversation IA réside comme fichier Markdown ou fichier ordinaire dans un seul dossier sur votre poste. Noura emploie aussi SQLite localement (index.sqlite) pour la recherche plein texte et les vues filtrées, mais cet index demeure un cache jetable hors de vos fichiers canoniques. Supprimez index.sqlite à tout moment : Noura reconstruit exactement le même espace à partir du disque. Les notes inchangées restent identiques octet pour octet, et les modifications externes via Git, Syncthing ou un autre éditeur se réconcilient proprement grâce aux contrôles de révision BLAKE3.',
				],
				diagram: {
					src: '/blog/diagrams/noura-vs-logseq-sqlite-shift-fr.webp',
					alt: 'Comparatif de flux entre le mode Logseq 2.0 DB avec miroir à sens unique et Noura avec fichiers Markdown canoniques et index jetable',
					caption: 'En mode DB de Logseq 2.0, graph.sqlite prime et écrase les modifications du miroir. Dans Noura, le disque fait foi et index.sqlite reste un simple cache.',
					width: 1840,
					height: 860,
				},
				figure: {
					src: '/screens/files.webp',
					alt: 'L’application de bureau Noura affichant un dossier Markdown ordinaire à côté d’une note ouverte',
					caption:
						'Dans Noura, le dossier sur disque fait toujours foi. SQLite sert uniquement de cache de recherche local reconstruit à partir de vos fichiers.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'documents-and-workflows-vs-outliner',
				heading: 'Documents complets et outils intégrés face à un planificateur à puces',
				paragraphs: [
					'Logseq reste très efficace quand votre travail se prête aux listes à puces imbriquées. Les journaux quotidiens, le zoom sur un bloc, les références entre blocs et les requêtes Datalog conviennent bien aux journaux de recherche et à la capture rapide. En mode DB, les classes typées et l’héritage de propriétés poussent encore plus loin cette approche structurée.',
					'La gêne arrive quand un espace de travail doit porter de vrais documents et le suivi quotidien. Rédiger une proposition client, une spécification technique ou un long article dans des puces imbriquées devient vite étriqué, et exporter du texte propre hors de Logseq demande souvent un nettoyage.',
					'Noura part de vrais documents dans un éditeur Markdown WYSIWYG natif, puis ajoute les outils quotidiens via huit extensions WebAssembly officielles activables dossier par dossier. Tâches offre des vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes. Projets réunit Tableau, Liste et Fichiers sur le même dossier. Calendrier affiche les grilles mensuelle, hebdomadaire et quotidienne avec vos tâches datées. Dictée et Transcription de réunions tournent localement sur votre appareil sans envoyer d’audio dans le nuage, et déposent des transcriptions propres directement dans le dossier. Logseq n’inclut pas de transcription de réunions hors ligne et s’appuie sur des marqueurs TODO dans le texte et des requêtes manuelles.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'L’application Noura affichant l’extension Tâches avec les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes',
					caption:
						'Tâches, Projets, Calendrier, Dictée et Transcription de réunions sont des extensions WebAssembly optionnelles appuyées sur des fichiers Markdown ordinaires.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'rust-speed-and-calmer-ui',
				heading: 'Vitesse Rust native, interface plus calme et synchro MIT',
				paragraphs: [
					'Logseq repose sur Electron et ClojureScript, avec un moteur Chromium sous le capot. Sur de grands graphes, le temps de démarrage, la mémoire utilisée et le chargement des modules se font sentir, dans une interface chargée en panneaux de graphe et blocs de requêtes.',
					'Noura est un binaire natif écrit en Rust avec egui et eframe pour macOS, Windows et Linux. Le lancement reste vif, la consommation de mémoire vive reste basse et chaque écran ne montre que ce dont la tâche en cours a besoin. Coupez les extensions sur un dossier de rédaction : Noura redevient un éditeur Markdown sobre et rapide.',
					'Les licences et la synchronisation diffèrent aussi. Logseq est sous licence AGPL-3.0 et réserve Logseq Sync aux contributeurs payants, alors que les outils tiers de synchronisation de fichiers supportent mal les bases SQLite actives. Noura publie sous licence MIT à la fois le client de bureau et le serveur officiel de synchronisation chiffrée de bout en bout. L’usage local reste gratuit hors ligne sans compte. Pour la synchronisation hébergée chiffrée, Noura propose un forfait Gratuit (100 Mo, 1 espace, jusqu’à 4 membres), Standard à 4 $/mois facturé annuellement (5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus à 8 $/mois facturé annuellement (10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres). Vous pouvez aussi auto-héberger le serveur officiel MIT sur SQLite ou PostgreSQL sans frais de licence.',
				],
			},
			{
				id: 'long-running-agents-and-orbs',
				heading: 'Des agents persistants intégrés (Orbs)',
				paragraphs: [
					'Fin 2026, l’IA dans un espace de travail passe par des agents persistants qui tournent dans la durée, se déclenchent selon un horaire ou un événement, conservent une mémoire sur plusieurs semaines et mettent à jour de vrais fichiers. En local, des outils comme OpenClaw ont montré l’utilité d’agents continus sur sa propre machine. Dans le nuage, des services comme Claude Duet, Grok Bot, Meta Muse et Manus hébergent ces agents dans des machines virtuelles distantes.',
					'Confier ses agents persistants à une machine virtuelle hébergée comporte un risque concret. Lors de son intégration et de son arrêt progressif chez Meta en 2026, Manus a dû effacer des mois de données utilisateurs de ses espaces en ligne. Lorsque les consignes, les déclencheurs et la mémoire d’un agent vivent chez un fournisseur, un rachat ou une fermeture emporte vos automatisations.',
					'Noura intègre ces agents persistants directement dans le dossier local sous forme d’Orbs. Chaque Orb a ses instructions en Markdown ordinaire et garde sa mémoire persistante en Markdown dans votre espace, à côté de vos notes, tâches et transcriptions. Les Orbs se lancent à la demande, à heure fixe ou sur événement, par exemple dès qu’une transcription de réunion se termine. Comme une consigne textuelle n’arrête jamais une injection de prompt, le noyau Rust applique les garde-fous : des Grants délimitent précisément les dossiers, outils et hôtes autorisés, et la règle des deux met en pause tout appel sortant risqué dès qu’une exécution mêle fichiers privés et source externe non fiable. Vous choisissez le fournisseur de modèle : vos propres clés API (BYOK), ChatGPT Plus ou Pro, ou Ollama en local.',
					'Logseq ne propose pas de moteur d’agents persistants intégré. Pointer un agent local externe vers un graphe Logseq 2.0 DB bute sur SQLite, puisque Markdown Mirror reste en lecture seule et écrase toute écriture externe.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface du chat IA et des Orbs de Noura agissant sur des fichiers Markdown locaux sous contrôle de permissions',
					caption:
						'Les Orbs enregistrent leurs instructions et leur mémoire persistante en Markdown dans votre dossier, encadrés par les Grants et la règle des deux.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'side-by-side-comparison',
				heading: 'Noura vs Logseq en un coup d’œil',
				paragraphs: [
					'En décembre 2026, les deux branches de Logseq coexistent : Logseq 2.0 DB reçoit les nouvelles fonctions sur SQLite, tandis que Logseq OG reste en maintenance sur Markdown et Org-mode.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Logseq (2.0 DB et OG)'],
					rows: [
						[
							'Stockage canonique',
							'Fichiers Markdown et fichiers ordinaires dans un dossier ; SQLite reste un cache jetable',
							'2.0 DB : base SQLite locale ; OG : fichiers Markdown ou Org (maintenance seule)',
						],
						[
							'Éditeurs externes et Git',
							'Édition bidirectionnelle avec VS Code, Neovim, Git et contrôles BLAKE3',
							'2.0 DB : Markdown Mirror à sens unique ; OG : édition directe sur fichiers',
						],
						[
							'Modèle d’écriture',
							'Éditeur Markdown WYSIWYG orienté documents avec fichiers standards',
							'Planificateur strict par blocs à puces centré sur le journal quotidien',
						],
						[
							'Tâches, Projets, Calendrier',
							'Extensions Wasm intégrées : Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes), Projets (Tableau, Liste, Fichiers), Calendrier',
							'Marqueurs TODO dans le texte, dates planifiées et requêtes Datalog',
						],
						[
							'Dictée et transcription',
							'Extensions locales intégrées de Dictée et Transcription de réunions sur l’appareil',
							'Non intégrées ; nécessite des outils externes ou bricolages',
						],
						[
							'Agents IA persistants',
							'Orbs intégrés avec mémoire Markdown, planification, Grants et règle des deux (BYOK, ChatGPT Plus/Pro, Ollama)',
							'Aucun moteur d’agents persistants intégré ; modules IA communautaires seulement',
						],
						[
							'Moteur de bureau',
							'Rust natif + egui (macOS, Windows, Linux)',
							'Electron + ClojureScript (macOS, Windows, Linux)',
						],
						[
							'Système d’extensions',
							'Extensions WebAssembly isolées dans Wasmtime (SDK Rust ou TypeScript) sur la même frontière que le natif',
							'Extensions JavaScript ; de nombreux modules Markdown ont cassé en 2.0 DB',
						],
						[
							'Licence libre',
							'MIT (client de bureau et serveur de synchronisation officiel)',
							'AGPL-3.0 (application de bureau)',
						],
						[
							'Synchro et tarifs',
							'Hébergée E2EE gratuite (100 Mo, 4 membres), Standard 4 $/mois an (5 $ mensuel), Plus 8 $/mois an (10 $ mensuel), ou serveur MIT auto-hébergé à 0 $',
							'Logseq Sync réservé aux soutiens payants ; Syncthing/Git risqués sur SQLite en 2.0 DB',
						],
						[
							'Applications mobiles',
							'Prévues sur la feuille de route (bureau livré aujourd’hui)',
							'Applications iOS et Android disponibles',
						],
					],
				},
			},
			{
				id: 'when-logseq-still-fits',
				heading: 'Quand Logseq reste le meilleur choix',
				paragraphs: [
					'Changer d’outil demande du temps : mieux vaut vérifier clairement ce que vous utilisez vraiment dans Logseq.',
				],
				bullets: [
					'Logseq 2.0 DB convient mieux si votre travail repose sur le plan par blocs, les classes typées avec héritage de propriétés et les requêtes Datalog, et que SQLite comme stockage principal vous va.',
					'Logseq OG garde du sens si vous tenez à Org-mode ou au journal à puces sur fichiers simples et acceptez une version figée en maintenance.',
					'Pour l’édition sur iOS ou Android dès maintenant, Logseq garde l’avantage : Noura livre aujourd’hui ses versions natives macOS, Windows et Linux pendant que le mobile suit sur la feuille de route.',
					'Noura s’impose si vos fichiers Markdown doivent rester canoniques, si vous rédigez de vrais documents avec Tâches, Projets, Calendrier et transcription hors ligne, et si vous voulez des Orbs persistants en sécurité sur le même dossier.',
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
				id: 'moving-your-markdown-notes',
				heading: 'Tester Noura sur une copie de votre dossier Logseq',
				paragraphs: [
					'Si vous venez de Logseq OG, copiez vos dossiers pages et journals dans un nouveau répertoire et ouvrez-le dans Noura. Noura lit le Markdown standard directement sans importer vos notes dans une base de données, et laisse les fichiers non modifiés identiques octet pour octet. Si vous utilisez Logseq 2.0 DB, exportez ou générez une copie Markdown Mirror dans un dossier neuf puis ouvrez-le dans Noura.',
					'Téléchargez Noura gratuitement sous licence MIT pour macOS, Windows ou Linux, activez Tâches, Projets, Calendrier, Transcription ou IA dans Réglages > Extensions, et gardez chaque fichier lisible hors de l’application pour de bon.',
				],
			},
		],
		takeaways: [
			'Logseq 2.0 Beta (13 juillet 2026) a fait de SQLite le stockage canonique et mis Logseq OG en maintenance ; Noura garde les fichiers Markdown canoniques et limite SQLite à un cache jetable.',
			'Noura combine un éditeur natif en Rust avec des extensions WebAssembly intégrées pour Tâches, Projets, Calendrier, Dictée et Transcription hors ligne.',
			'Les Orbs de Noura apportent des agents persistants et planifiés avec mémoire Markdown, Grants et règle des deux directement sur votre dossier local.',
		],
		relatedLinks: [
			{
				label: 'Les 7 meilleures alternatives à Logseq',
				href: '/fr/blog/best-logseq-alternatives/',
			},
			{
				label: 'SQLite comme cache jetable',
				href: '/fr/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Isoler les agents IA avec la règle des deux',
				href: '/fr/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
			{ label: 'Découvrir les Orbs', href: '/fr/product/orbs/' },
		],
		faqs: [
			{
				question:
					'Qu’est-il arrivé aux fichiers Markdown simples dans Logseq 2.0 ?',
				answer:
					'Le 13 juillet 2026, Logseq a lancé Logseq 2.0 Beta appuyé sur SQLite comme branche principale et placé Logseq OG (Markdown) en maintenance uniquement, avec correctifs de sécurité sans nouvelles fonctions. Logseq DB propose Markdown Mirror, un export à sens unique en lecture seule qui écrase toute modification externe.',
			},
			{
				question:
					'En quoi l’usage de SQLite dans Noura diffère-t-il de Logseq DB ?',
				answer:
					'Dans Logseq 2.0 DB, SQLite contient votre graphe canonique. Dans Noura, les fichiers Markdown et ordinaires sur disque portent tout l’état durable, tandis que index.sqlite sert uniquement de cache de recherche local jetable. Supprimez index.sqlite à tout moment : Noura reconstruit exactement le même état depuis votre dossier.',
			},
			{
				question:
					'Puis-je ouvrir mes fichiers Markdown Logseq actuels dans Noura ?',
				answer:
					'Oui. Copiez vos dossiers pages et journals de Logseq OG (ou un export Markdown de Logseq DB) dans un dossier de test et ouvrez-le dans Noura. Noura lit le Markdown standard directement et laisse les notes inchangées identiques octet pour octet. Les blocs de requêtes Datalog restent en texte brut jusqu’à ce que vous les remplaciez par les vues de Noura.',
			},
			{
				question:
					'Comment les Orbs de Noura se comparent-ils aux agents en ligne ou à OpenClaw ?',
				answer:
					'Les agents hébergés comme Claude Duet, Grok Bot, Meta Muse et Manus gardent mémoire et routines sur des machines virtuelles tierces, avec le risque fournisseur illustré par l’effacement de données de Manus en 2026. Les Orbs de Noura stockent consignes et mémoire en Markdown dans votre propre dossier, avec Grants et règle des deux appliqués par le noyau Rust.',
			},
			{
				question: 'Noura propose-t-il des applications mobiles comme Logseq ?',
				answer:
					'Pas encore. Noura offre aujourd’hui des applications de bureau natives en Rust sur macOS, Windows et Linux. Les versions mobiles figurent sur la feuille de route et réutiliseront la crate Rust app-core indépendante de l’interface.',
			},
		],
	},
	es: {
		slug: 'noura-vs-logseq',
		title:
			'Noura vs. Logseq: archivos Markdown simples frente a una base SQLite',
		metaTitle: 'Noura vs. Logseq: Markdown simple vs. base SQLite | Noura',
		description:
			'Compara Noura y Logseq tras el cambio a SQLite en 2026: carpetas Markdown simples, velocidad nativa en Rust, Tareas y Calendario integrados y Orbs locales.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'El 13 de julio de 2026, Logseq lanzó la beta de Logseq 2.0 respaldada por SQLite y pasó la versión en Markdown plano (Logseq OG) a modo de mantenimiento. Si elegiste Logseq para que tus notas vivieran como archivos de texto normales, esa división debilita el motivo principal de tu elección. Noura mantiene los archivos Markdown simples como fuente oficial dentro de una carpeta, usa SQLite estrictamente como caché desechable y reúne en una aplicación nativa en Rust Tareas, Proyectos, Calendario, transcripción sin conexión y Orbs persistentes.',
		heroVisual: {
			src: '/blog/noura-vs-logseq.webp',
			alt: 'Comparación lado a lado entre la arquitectura de carpetas Markdown simples de Noura y la base de datos SQLite de Logseq',
			caption:
				'Logseq 2.0 trasladó el estado principal a una base de datos SQLite, mientras que Noura mantiene archivos Markdown simples en disco y emplea SQLite solo como caché reconstruible.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'july-2026-sqlite-shift',
				heading: 'Qué cambió cuando Logseq pasó a SQLite en 2026',
				paragraphs: [
					'Durante años, Logseq destacó entre las aplicaciones de notas abiertas porque guardaba cada diario y cada página como un archivo Markdown u Org-mode normal. Podías versionar un grafo en Git, sincronizarlo con Syncthing o iCloud, buscar en él con ripgrep y abrir cualquier nota en Neovim o VS Code.',
					'Eso cambió el 13 de julio de 2026, cuando Logseq publicó Logseq 2.0 Beta alrededor de una base de datos SQLite local y dejó la aplicación original basada en archivos (Logseq OG) en modo de mantenimiento. Logseq OG todavía recibe parches de seguridad y actualizaciones de Electron, pero todas las funciones nuevas van a la versión de base de datos.',
					'Llevar el almacenamiento principal a SQLite habilita propiedades tipadas, etiquetas como clases y consultas estructuradas más rápidas dentro de Logseq. A cambio, rompe las garantías de archivos planos que atrajeron a mucha gente. Sincronizar un archivo SQLite binario activo con Syncthing, Git o iCloud conlleva riesgo de bloqueos y corrupción de la base, y muchos usuarios no quieren encerrar años de notas en un único archivo binario. Logseq añadió Markdown Mirror para proyectar el grafo en disco, pero funciona en un solo sentido: la base sobrescribe las ediciones externas y los grafos grandes sufren lentitud y picos de CPU al sincronizar el espejo. Además, muchos plugins de Markdown dejaron de funcionar durante la reescritura, agotando a quienes ya llevaban años esperando betas.',
					'Noura aplica la regla contraria. Cada nota, tarea, proyecto, evento de calendario, transcripción de reunión y chat de IA vive como un archivo Markdown o un archivo normal dentro de una carpeta en tu equipo. Noura también usa SQLite en local (index.sqlite) para búsqueda instantánea de texto completo y vistas filtradas, pero lo trata estrictamente como caché desechable fuera de tus archivos reales. Borra index.sqlite en cualquier momento y Noura reconstruye exactamente el mismo espacio desde el disco. Los archivos sin modificar quedan idénticos byte por byte, y los cambios externos desde Git, Syncthing u otro editor se concilian sin problemas con comprobaciones de revisión BLAKE3.',
				],
				diagram: {
					src: '/blog/diagrams/noura-vs-logseq-sqlite-shift-es.webp',
					alt: 'Comparación de flujo entre el modo Logseq 2.0 DB con Markdown Mirror unidireccional frente a Noura con archivos Markdown principales y caché index.sqlite desechable',
					caption:
						'En el modo DB de Logseq 2.0, graph.sqlite manda y sobrescribe los cambios en Markdown Mirror. En Noura, los archivos en disco siempre ganan y index.sqlite solo acelera la búsqueda.',
					width: 1840,
					height: 860,
				},
				figure: {
					src: '/screens/files.webp',
					alt: 'Aplicación de escritorio de Noura mostrando una carpeta Markdown simple junto a una nota abierta',
					caption:
						'En Noura, la carpeta en disco es siempre la fuente de verdad. SQLite actúa solo como caché local de búsqueda que se reconstruye desde tus archivos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'documents-and-workflows-vs-outliner',
				heading:
					'Documentos completos y flujos integrados frente a un esquema de viñetas',
				paragraphs: [
					'Logseq brilla cuando tu forma de pensar encaja en listas con viñetas anidadas. Los diarios, el zoom rápido sobre bloques, las referencias entre bloques y las consultas Datalog hacen que capturar ideas y enlazar investigación resulte natural. En el modo DB, las clases tipadas y la herencia de propiedades llevan ese modelo estructurado aún más lejos.',
					'La fricción aparece cuando un espacio tiene que sostener documentos largos y ejecución diaria. Redactar una propuesta comercial, una especificación técnica o un artículo extenso dentro de viñetas con sangría resulta incómodo, y compartir Markdown limpio con alguien fuera de Logseq suele requerir limpiar marcas de bloque y sintaxis de consulta.',
					'Noura parte de documentos normales en un editor Markdown WYSIWYG nativo y añade los flujos cotidianos mediante ocho plugins WebAssembly oficiales que puedes activar o desactivar por carpeta. Tareas incluye vistas dedicadas de Hoy, Próximos 7 días, Todas y Mis listas. Proyectos reúne vistas de Tablero, Lista y Archivos sobre la misma carpeta. Calendario muestra cuadrículas de mes, semana y día con tus tareas fechadas junto a los eventos. Dictado y Transcripción de reuniones corren localmente en tu equipo sin subir audio a la nube y guardan transcripciones limpias directo en tu carpeta. Logseq carece de transcripción de reuniones sin conexión y depende de marcas TODO en el texto y consultas manuales para seguir tareas.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Aplicación de escritorio de Noura mostrando el plugin integrado de Tareas con las vistas Hoy, Próximos 7 días, Todas y Mis listas',
					caption:
						'Tareas, Proyectos, Calendario, Dictado y Transcripción de reuniones se incluyen como plugins WebAssembly opcionales respaldados por archivos Markdown simples.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'rust-speed-and-calmer-ui',
				heading: 'Velocidad nativa en Rust, interfaz más serena y sincronización MIT',
				paragraphs: [
					'Logseq funciona sobre Electron y ClojureScript, con un proceso de navegador Chromium debajo. En grafos grandes, el arranque en frío, la memoria y la carga de plugins se acumulan, mientras la pantalla concentra controles del grafo, bloques de consulta y paneles laterales.',
					'Noura es un binario nativo escrito en Rust con egui y eframe para macOS, Windows y Linux. Inicia rápido, usa poca RAM y cada pantalla muestra únicamente lo que pide la tarea actual. Si apagas todos los plugins en una carpeta de redacción, Noura se comporta como un editor Markdown sobrio y veloz.',
					'La licencia y la sincronización también se separan. Logseq usa AGPL-3.0 y reserva Logseq Sync para patrocinadores de pago, mientras las herramientas de sincronización de archivos chocan con las bases SQLite del modo DB. Noura publica tanto la aplicación de escritorio como el servidor oficial de sincronización cifrada de extremo a extremo bajo licencia MIT. El uso local sin conexión es gratuito para siempre y sin cuenta. Si quieres sincronización E2EE alojada, Noura ofrece un plan Gratis (100 MB, 1 espacio de trabajo, hasta 4 miembros), Standard a $4/mes con facturación anual ($5 mensual, 1 GB, hasta 20 miembros) y Plus a $8/mes anual ($10 mensual, 10 GB, 10 espacios, hasta 20 miembros). Quienes prefieran costo cero pueden autoalojar el servidor oficial MIT en SQLite o PostgreSQL.',
				],
			},
			{
				id: 'long-running-agents-and-orbs',
				heading: 'Agentes persistentes integrados (Orbs)',
				paragraphs: [
					'A finales de 2026, la IA dentro de un espacio de trabajo se apoya en agentes persistentes que despiertan por horario o por evento, conservan contexto durante semanas y actualizan trabajo real por su cuenta. En local, herramientas como OpenClaw mostraron lo útiles que son los agentes continuos en tu propia máquina. En la nube, servicios como Claude Duet, Grok Bot, Meta Muse y Manus colocan agentes persistentes en máquinas virtuales alojadas.',
					'Dejar tus agentes en una máquina virtual ajena implica un riesgo claro de custodia. Durante su cierre e integración en Meta en 2026, Manus tuvo que borrar meses de datos de usuarios de sus espacios en la nube. Cuando las instrucciones, los horarios y la memoria acumulada de un agente viven en el servidor de otra empresa, una compra o un cierre borra las rutinas que construiste.',
					'Noura integra agentes persistentes directamente en la carpeta local en forma de Orbs. Cada Orb se define con instrucciones en Markdown simple y guarda su memoria persistente en Markdown dentro de tu carpeta, justo junto a tus notas, tareas y transcripciones. Los Orbs corren bajo demanda, por horario o ante eventos como el fin de una transcripción de reunión. Como un texto de instrucciones nunca frena una inyección de prompts, el núcleo en Rust aplica las barreras: los Grants acotan qué carpetas, herramientas y servidores puede tocar un Orb, y la Regla de Dos detiene llamadas salientes riesgosas cada vez que una ejecución combina archivos privados con entradas externas no confiables. Tú eliges el motor de modelos: tus propias claves API (BYOK), ChatGPT Plus o Pro, u Ollama en local.',
					'Logseq carece de un motor nativo de agentes persistentes. Apuntar un agente local externo hacia un grafo de Logseq 2.0 DB choca directo contra SQLite, ya que Markdown Mirror es de solo lectura y sobrescribe cualquier cambio escrito en disco.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat IA y Orbs de Noura operando sobre archivos Markdown simples bajo controles de permisos',
					caption:
						'Los Orbs guardan sus instrucciones y memoria persistente en Markdown simple dentro de tu carpeta, protegidos por Grants y comprobaciones en tiempo de ejecución de la Regla de Dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'side-by-side-comparison',
				heading: 'Noura vs. Logseq de un vistazo',
				paragraphs: [
					'En diciembre de 2026 conviven las dos ramas de Logseq: Logseq 2.0 DB recibe las novedades sobre SQLite, mientras Logseq OG sigue en modo de mantenimiento con archivos Markdown y Org.',
				],
				table: {
					headers: ['Dimensión', 'Noura', 'Logseq (2.0 DB y OG)'],
					rows: [
						[
							'Almacenamiento principal',
							'Markdown simple y archivos normales en una carpeta; SQLite es caché desechable',
							'2.0 DB: base SQLite local; OG: archivos Markdown u Org (solo mantenimiento)',
						],
						[
							'Editores externos y Git',
							'Edición bidireccional completa con VS Code, Neovim, Git y comprobaciones BLAKE3',
							'2.0 DB: Markdown Mirror es unidireccional; OG: admite edición directa de archivos',
						],
						[
							'Modelo de escritura',
							'Editor Markdown WYSIWYG orientado a documentos con archivos estándar limpios',
							'Esquema estricto de bloques con viñetas centrado en diarios',
						],
						[
							'Tareas, Proyectos y Calendario',
							'Plugins Wasm integrados: Tareas (Hoy, Próximos 7 días, Todas, Mis listas), Proyectos (Tablero, Lista, Archivos), Calendario (mes/semana/día)',
							'Estados TODO en línea, fechas programadas y consultas Datalog personalizadas',
						],
						[
							'Dictado y transcripción',
							'Plugins integrados locales de Dictado y Transcripción de reuniones en tu dispositivo',
							'Sin soporte integrado; requiere herramientas externas o soluciones comunitarias',
						],
						[
							'Agentes de IA persistentes',
							'Orbs integrados con memoria Markdown, horarios, Grants y Regla de Dos (BYOK, ChatGPT Plus/Pro, Ollama)',
							'Sin motor nativo de agentes persistentes; solo plugins comunitarios de IA',
						],
						[
							'Motor de escritorio',
							'Rust nativo + egui (macOS, Windows, Linux)',
							'Electron + ClojureScript (macOS, Windows, Linux)',
						],
						[
							'Sistema de plugins',
							'Plugins WebAssembly aislados en Wasmtime (SDK de Rust o TypeScript); las funciones integradas usan el mismo límite',
							'Plugins JavaScript; muchos plugins Markdown antiguos se rompieron en 2.0 DB',
						],
						[
							'Licencia abierta',
							'MIT (cliente de escritorio y servidor oficial de sincronización)',
							'AGPL-3.0 (aplicación de escritorio)',
						],
						[
							'Sincronización y precios',
							'E2EE alojado Gratis (100 MB, 4 miembros), Standard $4/mes anual ($5 mes), Plus $8/mes anual ($10 mes), o servidor autoalojado MIT por $0',
							'Logseq Sync exige patrocinio de pago; Syncthing y Git no son seguros con archivos SQLite de 2.0 DB',
						],
						[
							'Aplicaciones móviles',
							'Previstas en la hoja de ruta (escritorio disponible hoy)',
							'Aplicaciones para iOS y Android disponibles',
						],
					],
				},
			},
			{
				id: 'when-logseq-still-fits',
				heading: 'Cuándo sigue conviniendo Logseq',
				paragraphs: [
					'Cambiar de espacio de trabajo cuesta tiempo, así que conviene revisar con calma qué partes de Logseq usas de verdad cada día.',
				],
				bullets: [
					'Logseq 2.0 DB encaja mejor si tu trabajo depende de esquemas por bloques, clases tipadas con herencia de propiedades y consultas Datalog, y no te importa que SQLite sea tu almacén principal.',
					'Logseq OG sigue teniendo sentido si usas Org-mode o diarios clásicos en viñetas sobre archivos planos y aceptas una rama congelada en mantenimiento.',
					'Si editar en el teléfono hoy es prioridad, Logseq lleva ventaja porque ya tiene apps de iOS y Android, mientras Noura corre de forma nativa en macOS, Windows y Linux con el cliente móvil en camino.',
					'Noura encaja mejor si tus archivos Markdown deben seguir siendo la fuente de verdad, escribes documentos completos junto a Tareas, Proyectos, Calendario y transcripción sin conexión, y quieres Orbs persistentes trabajando de forma segura sobre esa misma carpeta.',
				],
				figure: {
					src: '/blog/apps/logseq.webp',
					alt: 'Interfaz de escritorio de Logseq mostrando el diario con esquema de viñetas anidadas y enlaces entre páginas',
					caption:
						'Vista de diario de Logseq con accesos laterales a pizarras, tarjetas de estudio y grafo, más viñetas anidadas enlazadas con dobles corchetes.',
					width: 983,
					height: 847,
				},
			},
			{
				id: 'moving-your-markdown-notes',
				heading: 'Prueba Noura con una copia de tu carpeta de Logseq',
				paragraphs: [
					'Si vienes de Logseq OG, copia tus carpetas pages y journals a un directorio nuevo y ábrelo en Noura. Noura lee Markdown estándar directamente sin importar tus notas a una base de datos, y deja intactos byte por byte los archivos que no edites. Si usas Logseq 2.0 DB, exporta o genera una copia de Markdown Mirror en una carpeta limpia y ábrela en Noura.',
					'Descarga Noura gratis bajo licencia MIT para macOS, Windows o Linux, activa Tareas, Proyectos, Calendario, Transcripción o IA en Ajustes > Complementos y conserva todos tus archivos legibles fuera de la aplicación para siempre.',
				],
			},
		],
		takeaways: [
			'Logseq 2.0 Beta (13 de julio de 2026) convirtió a SQLite en el almacén principal y pasó Logseq OG (Markdown plano) a mantenimiento; Noura mantiene Markdown plano como fuente oficial y deja SQLite como caché desechable.',
			'Noura combina un editor de escritorio nativo en Rust con plugins WebAssembly integrados para Tareas, Proyectos, Calendario, Dictado y Transcripción de reuniones sin conexión.',
			'Los Orbs de Noura llevan agentes persistentes y programables con memoria Markdown, Grants y comprobaciones de la Regla de Dos directo a tu carpeta local.',
		],
		relatedLinks: [
			{
				label: 'Las 7 mejores alternativas a Logseq en 2026',
				href: '/es/blog/best-logseq-alternatives/',
			},
			{
				label: 'SQLite como caché desechable',
				href: '/es/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Aislar agentes de IA con la Regla de Dos',
				href: '/es/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
			{ label: 'Explorar Orbs', href: '/es/product/orbs/' },
		],
		faqs: [
			{
				question:
					'¿Qué pasó con los archivos Markdown simples en Logseq 2.0?',
				answer:
					'El 13 de julio de 2026, Logseq lanzó Logseq 2.0 Beta sobre SQLite como línea principal y pasó Logseq OG (Markdown simple) a modo de mantenimiento, con parches de seguridad pero sin funciones nuevas. Logseq DB ofrece Markdown Mirror, una proyección unidireccional de solo lectura en disco que sobrescribe ediciones externas.',
			},
			{
				question:
					'¿En qué se diferencia el uso de SQLite en Noura frente a Logseq DB?',
				answer:
					'En Logseq 2.0 DB, SQLite guarda tu grafo principal. En Noura, los archivos Markdown y normales en disco conservan todo el estado duradero, mientras index.sqlite es estrictamente una caché local de búsqueda desechable fuera de tus archivos. Puedes borrar index.sqlite en cualquier momento y Noura reconstruye exactamente el mismo estado desde tu carpeta.',
			},
			{
				question:
					'¿Puedo abrir mis archivos Markdown de Logseq en Noura?',
				answer:
					'Sí. Copia tus carpetas pages y journals de Logseq OG (o una exportación Markdown de Logseq DB) a una carpeta de prueba y ábrela en Noura. Noura lee Markdown estándar directamente y mantiene los archivos sin cambios idénticos byte por byte. Los bloques de consultas Datalog propios de Logseq quedan como texto plano hasta que los sustituyas por vistas de Noura.',
			},
			{
				question:
					'¿Cómo se comparan los Orbs de Noura con agentes en la nube o con ejecutar OpenClaw sobre mis notas?',
				answer:
					'Los agentes en la nube como Claude Duet, Grok Bot, Meta Muse y Manus guardan la memoria y las rutinas en máquinas virtuales alojadas, con el riesgo de custodia visto en el borrado de datos de Manus en 2026. Los Orbs de Noura guardan instrucciones y memoria persistente como Markdown simple en tu propia carpeta, con Grants y comprobaciones de la Regla de Dos aplicados en el núcleo Rust de la aplicación.',
			},
			{
				question: '¿Noura tiene aplicaciones móviles como Logseq?',
				answer:
					'Todavía no. Hoy Noura ofrece aplicaciones de escritorio nativas en Rust para macOS, Windows y Linux. Los clientes móviles están en la hoja de ruta y compartirán el crate app-core en Rust sin dependencias de interfaz.',
			},
		],
	},
};
