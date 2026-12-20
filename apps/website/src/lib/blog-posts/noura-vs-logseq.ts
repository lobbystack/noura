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
				example: {
					beforeTitle: 'Logseq 2.0 DB with Markdown Mirror',
					beforeCode: [
						'Canonical store: graph.sqlite (single binary DB)',
						'Syncthing / Git / iCloud: unsafe on live SQLite files',
						'Markdown Mirror: one-way projection to mirror/markdown/',
						'Edit a mirrored .md file in VS Code:',
						'  -> Logseq DB overwrites your external edit',
						'Legacy Markdown plugins: broken in DB mode',
					].join('\n'),
					afterTitle: 'Noura plain folder with disposable index',
					afterPoints: [
						'Canonical store is plain Markdown and ordinary files inside one folder you own.',
						'Delete index.sqlite anytime and Noura rebuilds the same workspace from disk.',
						'Edit any note in VS Code, Neovim, or Git without losing changes; revision checks protect concurrent writes.',
					],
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
					'Noura starts from normal documents in a native WYSIWYG Markdown editor, then adds everyday workflows through six first-party WebAssembly plugins you can turn on or off per folder. Tasks ships with dedicated Today, Next 7 days, All, and My lists views. Projects gives you Board, List, and Files views over the same folder. Calendar renders month, week, and day grids with dated tasks right beside events. Dictation and Meeting Transcription run locally on your machine with no cloud audio upload, writing clean transcripts straight into your workspace folder. Logseq has no built-in offline meeting transcription and relies on inline TODO markers and custom queries for task management.',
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
				example: {
					beforeTitle: 'Logseq 2.0 DB avec Markdown Mirror',
					beforeCode: [
						'Source canonique : graph.sqlite (base binaire unique)',
						'Syncthing / Git / iCloud : risqués sur un fichier SQLite actif',
						'Markdown Mirror : export à sens unique vers mirror/markdown/',
						'Modifier un .md miroir dans VS Code :',
						'  -> Logseq DB écrase votre modification externe',
						'Anciennes extensions Markdown : cassées en mode DB',
					].join('\n'),
					afterTitle: 'Dossier simple Noura avec index jetable',
					afterPoints: [
						'La source canonique reste un dossier ordinaire de fichiers Markdown qui vous appartient.',
						'Supprimez index.sqlite quand vous voulez : Noura reconstruit l’espace depuis le disque.',
						'Éditez vos notes dans VS Code, Neovim ou Git sans écrasement silencieux grâce aux contrôles de révision.',
					],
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
					'Noura part de vrais documents dans un éditeur Markdown WYSIWYG natif, puis ajoute les outils quotidiens via six extensions WebAssembly officielles activables dossier par dossier. Tâches offre des vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes. Projets réunit Tableau, Liste et Fichiers sur le même dossier. Calendrier affiche les grilles mensuelle, hebdomadaire et quotidienne avec vos tâches datées. Dictée et Transcription de réunions tournent localement sur votre appareil sans envoyer d’audio dans le nuage, et déposent des transcriptions propres directement dans le dossier. Logseq n’inclut pas de transcription de réunions hors ligne et s’appuie sur des marqueurs TODO dans le texte et des requêtes manuelles.',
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
};
