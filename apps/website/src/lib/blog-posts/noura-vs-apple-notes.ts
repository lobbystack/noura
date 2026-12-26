import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-apple-notes',
		title:
			'Noura vs. Apple Notes: Live Markdown Folders, Cross-Platform Apps, and Orbs',
		metaTitle: 'Noura vs. Apple Notes: Plain Markdown, E2EE & Orbs | Noura',
		description:
			'Compare Noura and Apple Notes (macOS Tahoe / iOS 26) on live Markdown folders vs. export, Windows/Linux apps, ADP encryption, MCP, transcription, and Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Apple Notes on macOS Tahoe and iOS 26 is far more capable than older comparisons admit: it now imports and exports Markdown, records and transcribes audio with Apple Intelligence summaries, and supports end-to-end encryption through iCloud Advanced Data Protection. Noura takes a different path for people who want a live plain Markdown folder on disk, native Windows and Linux desktop apps, MIT open-source self-hostable sync, built-in Tasks and Projects, and autonomous Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-apple-notes.webp',
			alt: 'Noura vs. Apple Notes comparison graphic showing the Noura and Apple Notes app icons side by side',
			caption:
				'Apple Notes pairs tight macOS and iOS integration with iCloud storage. Noura keeps notes, tasks, projects, calendar items, transcripts, and agent memory as live Markdown files in one folder.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'apple-notes-in-2026-and-its-limits',
				heading: 'What Apple Notes gets right in 2026 and where it stops',
				paragraphs: [
					'Apple Notes comes preinstalled on every Mac, iPhone, and iPad, launches instantly, and covers everyday capture well. With macOS Tahoe and iOS 26, Apple closed several long-standing gaps. You can now import .md files directly, copy rich selections as Markdown, and export individual notes via File > Export To > Markdown on Mac or the Share sheet on iPhone and iPad. Built-in audio recording generates searchable transcripts with Apple Intelligence summaries on supported Apple Silicon devices, alongside Math Notes, Apple Pencil handwriting, document scanning, Smart Folders, and system-wide Quick Note.',
					'Privacy also improved for users who turn on Apple’s Advanced Data Protection (ADP) for iCloud. With ADP enabled, synced Apple Notes and their attachments use end-to-end encryption backed by keys held on your trusted Apple devices, in addition to per-note locks protected by a device passcode or custom password.',
					'The catch sits beneath the interface. Apple Notes still stores your library inside a proprietary internal database (NoteStore) synced through iCloud. Markdown export creates a one-way snapshot whose audio blocks and rich attachments flatten or drop, and editing the exported copy never updates Apple Notes. Outside Apple hardware, there are still no native Windows, Linux, or Android apps; you fall back to a stripped-down iCloud.com web editor that lacks offline access and runs into web-access restrictions when ADP is turned on. Heavy users on macOS Tahoe and iOS 26 also continue to run into table formatting quirks and sluggish indexing once a library grows into thousands of notes.',
				],
				figure: {
					src: '/blog/apps/apple-notes.webp',
					alt: 'Apple Notes macOS window showing the Folders sidebar, formatting toolbar, and Math Notes editor',
					caption:
						'Apple Notes on macOS showing its Folders sidebar, toolbar, and Math Notes editor.',
					width: 1392,
					height: 988,
				},
			},
			{
				id: 'live-markdown-folder-vs-export',
				heading: 'A live plain Markdown folder vs. one-way Markdown export',
				paragraphs: [
					'Exporting a note to Markdown helps when you want to leave an app. Living in a plain Markdown folder changes how you work every day. Noura stores notes, tasks, project briefs, calendar items, meeting transcripts, and AI conversations as ordinary .md files inside a single folder you control on your drive.',
					'Because the folder itself is the canonical copy, VS Code, Neovim, Git, rsync, and local coding agents can read and edit files directly on disk while Noura stays open. Unchanged notes remain byte-for-byte identical when opened and closed, and stable object IDs survive file moves and renames in Noura or Finder.',
					'Noura uses SQLite for fast full-text search, strictly outside your workspace folder as a disposable cache. Delete every index.sqlite file on disk and Noura rebuilds the exact same workspace state from your Markdown files.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every note, task, project brief, calendar entry, and transcript in Noura lives as a regular Markdown file in one folder on disk.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-calendar-and-offline-transcription',
				heading:
					'Built-in Tasks, Projects, Calendar, and cross-platform offline transcription',
				paragraphs: [
					'Apple Notes gives you basic checklists inside notes, while real task tracking, project boards, and schedules split your work across Apple Reminders, Apple Calendar, and third-party tools. Apple Notes also has no plugin architecture and no public API beyond Apple Shortcuts and AppleScript.',
					'Noura keeps a small native Rust core (built with egui via eframe) for local files, search, the WYSIWYG Markdown editor, and the local speech kernel. Every workflow beyond notes ships as an optional, replaceable WebAssembly plugin running in Wasmtime on the same capability boundary used by third-party Rust and TypeScript plugins. Enable only what each folder needs in Settings > Plugins:',
				],
				bullets: [
					'Tasks provides Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links back to workspace notes.',
					'Projects organizes multi-step work in Board, List, and Files views stored in the same Markdown folder.',
					'Calendar renders month, week, and day grids alongside dated tasks without syncing a separate calendar app.',
					'Dictation and Meeting Transcription capture microphone or system audio locally offline on macOS, Windows, and Linux, writing clean Markdown transcripts straight into your folder with zero cloud upload and no Apple Silicon requirement.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura native Tasks plugin showing Today, Next 7 days, All, and My lists views inside the Rust desktop app',
					caption:
						'Noura Tasks runs as a built-in WebAssembly plugin with native views backed by ordinary Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-and-mcp-vs-apple-intelligence',
				heading: 'Long-running Orbs agents and local MCP vs. Apple Intelligence',
				paragraphs: [
					'Apple Intelligence brings handy in-note Writing Tools, proofreading, and audio transcript summaries on newer Apple hardware. Even so, Apple Notes exposes no public API and no MCP server for external coding agents like Claude Code or Cursor, and Apple Intelligence waits for you to highlight text or tap Summarize inside one open note.',
					'Everyday agent work in 2026 has moved toward persistent routines that keep memory across sessions and run on schedules or workspace events. Today most people face an awkward split between maintaining a DIY local daemon like OpenClaw on their own machine or handing files and credentials to cloud VMs like Claude Duet, Grok Bot, Meta Muse, and Manus. When Manus had to wipe months of user data during its 2026 Meta acquisition unwind, it showed the downside of leaving working memory on a vendor’s virtual machine.',
					'Noura brings persistent agents directly to your local Markdown folder through Orbs. An Orb is a plain Markdown file containing instructions, saves its long-term memory as Markdown beside your notes, and runs on demand, on a schedule, or when an event fires (for example, when a meeting transcript finishes writing to disk).',
					'Security checks live in the Rust runtime instead of relying on prompt discipline. Signed per-device Grants cap which folders, tools, and network hosts an Orb can touch. Whenever a run reads untrusted content from the web, a shared edit, or a tool response, Noura enforces the Rule of Two and pauses outbound requests before workspace text can leave your computer. Orbs connect to BYOK API keys, ChatGPT Plus/Pro sign-in, or local Ollama models, while external agents can use local noura mcp over the same Rust services or edit your Markdown folder directly.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura Orbs execute scheduled and event-driven routines directly on your Markdown folder under signed Grants and Rule of Two outbound checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-icloud-pricing-and-platforms',
				heading: 'Encryption, iCloud pricing, and cross-platform reality',
				paragraphs: [
					'Apple Notes offers real end-to-end encryption once you opt into iCloud Advanced Data Protection, though sync stays tied to an Apple ID and Apple’s cloud infrastructure, and ADP restricts web access on iCloud.com. Noura encrypts every synced byte on your device before upload by default so the sync server only ever holds ciphertext. Both Noura’s desktop app and its sync server are MIT open source, so you can self-host encrypted sync on SQLite or PostgreSQL at zero license cost.',
					'Both apps start free, with different ceilings. Apple Notes has no app fee, yet every synced note, PDF scan, and voice recording shares Apple’s 5 GB free iCloud quota with Photos, Mail, iCloud Drive, and iPhone backups. That 5 GB fills quickly, nudging most users to iCloud+ at $0.99/mo (50 GB), $2.99/mo (200 GB), or $9.99/mo (2 TB).',
					'Noura’s native Rust desktop app is free, MIT open source, and unlimited offline with no account required. If you want hosted end-to-end encrypted sync, Noura offers Free ($0, 100 MB, 1 workspace, up to 4 members), Standard ($4/mo billed yearly or $5 monthly, 1 GB, up to 20 members), and Plus ($8/mo yearly or $10 monthly, 10 GB, 10 workspaces, up to 20 members), plus $0 MIT self-hosting.',
					'Platform support is the sharpest dividing line. Apple Notes shines across macOS, iOS, and iPadOS, and offers only a stripped-down web interface on Windows or Linux with no native Android app. Noura ships native Rust desktop apps for macOS, Windows, and Linux today, while iOS and Android clients are still ahead on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. Apple Notes',
				paragraphs: [
					'Apple Notes is hard to beat for quick Apple-only capture. Noura is built for people who want portable Markdown files, native cross-platform desktops, open-source sync, and programmable agents.',
				],
				table: {
					headers: ['Capability', 'Noura', 'Apple Notes'],
					rows: [
						[
							'License & source',
							'MIT open source (desktop app and sync server)',
							'Closed source, bundled with Apple OSes',
						],
						[
							'Storage format',
							'Live plain Markdown (.md) folder on disk; disposable external SQLite cache',
							'Proprietary NoteStore SQLite/Core Data DB; Markdown import/export via File > Export To > Markdown',
						],
						[
							'External editors & Git',
							'Direct live editing and clean Git diffs; unchanged files stay byte-for-byte identical',
							'No live .md folder editing; export is a one-way copy that drops audio blocks',
						],
						[
							'Encryption & sync',
							'Default zero-knowledge E2EE hosted sync or MIT self-hosted server (SQLite/PostgreSQL)',
							'iCloud sync; full E2EE when Advanced Data Protection (ADP) is enabled, tied to Apple ID',
						],
						[
							'2026 pricing',
							'Free unlimited desktop; hosted E2EE $0 Free (100 MB), $4/mo yr Standard, $8/mo yr Plus; $0 self-host',
							'Free app; 5 GB shared iCloud free; iCloud+ $0.99/mo (50 GB), $2.99/mo (200 GB), $9.99/mo (2 TB)',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in Wasm plugins: Tasks (Today, Next 7 days, All, My lists), Projects (Board, List, Files), Calendar',
							'Basic checklists in notes; full tasks and schedules live in separate Reminders and Calendar apps',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription to Markdown on macOS, Windows, and Linux',
							'Built-in audio recording, searchable transcripts, and Apple Intelligence summaries on supported Apple devices',
						],
						[
							'Extensibility & API',
							'Sandboxed WebAssembly plugins (Rust or TypeScript SDK) + local noura mcp',
							'No plugin system, no public API, and no MCP server (Shortcuts / AppleScript only)',
						],
						[
							'AI & long-running agents',
							'Built-in AI chat, local noura mcp, and Orbs (Markdown memory, schedules/events, Grants, Rule of Two; BYOK, ChatGPT Plus/Pro, Ollama)',
							'In-note Apple Intelligence Writing Tools and transcript summaries; no autonomous agents',
						],
						[
							'Desktop platforms',
							'Native Rust apps on macOS, Windows, and Linux',
							'Native macOS only; stripped-down iCloud.com web UI on Windows and Linux',
						],
						[
							'Mobile & stylus',
							'iOS and Android clients on roadmap',
							'Native iOS and iPadOS apps with Apple Pencil, Math Notes, and document scanning',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which app fits your workflow',
				paragraphs: [
					'Stay with Apple Notes if you work exclusively on Mac, iPhone, and iPad, rely on Apple Pencil handwriting, Math Notes, or document scanning, and want zero-setup iOS and iPadOS sync today.',
					'Choose Noura if you want live plain Markdown files in a folder for Git and external editors, native desktop apps across macOS, Windows, and Linux, MIT open-source code with optional self-hosted E2EE sync, built-in Tasks, Projects, and Calendar, offline meeting transcription on any desktop OS, and Orbs agents backed by Grants and local MCP.',
					'To try Noura with existing notes, export a folder of notes from Apple Notes on macOS Tahoe via File > Export To > Markdown, open that folder directly in Noura, and turn on the plugins you want in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'macOS Tahoe and iOS 26 added Markdown import/export, audio transcription, and ADP end-to-end encryption to Apple Notes, yet notes still live inside the proprietary NoteStore database rather than a live .md folder.',
			'Apple Notes has no native Windows, Linux, or Android apps and no public API or MCP server; Noura runs natively in Rust on macOS, Windows, and Linux under the MIT license with direct Git/editor access and $0 self-hostable E2EE sync.',
			'Noura pairs plain Markdown storage with optional WebAssembly plugins for Tasks, Projects, Calendar, offline transcription, and long-running Orbs agents governed by signed Grants and the Rule of Two.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Bear',
				href: '/blog/noura-vs-bear/',
			},
			{
				label: 'Noura vs. Craft',
				href: '/blog/noura-vs-craft/',
			},
			{
				label: 'Noura vs. Obsidian',
				href: '/blog/noura-vs-obsidian/',
			},
			{
				label: 'Best Obsidian alternatives',
				href: '/blog/best-obsidian-alternatives/',
			},
		],
		faqs: [
			{
				question:
					'Does Apple Notes support Markdown on macOS Tahoe and iOS 26?',
				answer:
					'Yes. macOS Tahoe and iOS 26 added native Markdown import, Copy as Markdown, and File > Export To > Markdown. Even with export, Apple Notes still stores your live library inside its internal NoteStore database, so exporting creates a separate copy rather than letting Git, VS Code, or local agents edit your active notes in place like Noura does.',
			},
			{
				question:
					'How does Apple Notes Advanced Data Protection compare to Noura E2EE?',
				answer:
					'Enabling iCloud Advanced Data Protection (ADP) gives Apple Notes full end-to-end encryption using keys on your Apple devices, while remaining tied to an Apple ID and restricting iCloud.com web access. Noura enables zero-knowledge E2EE by default across hosted plans (starting at $0 for 100 MB) and lets you self-host its MIT-licensed sync server on SQLite or PostgreSQL.',
			},
			{
				question: 'Can I use Apple Notes natively on Windows, Linux, or Android?',
				answer:
					'No. Apple Notes has native apps only on macOS, iOS, and iPadOS. Windows and Linux users rely on a stripped-down iCloud.com web editor without offline access, and Android has no native app. Noura ships native Rust desktop apps for macOS, Windows, and Linux today, with iOS and Android on the roadmap.',
			},
			{
				question:
					'Can AI agents or MCP servers connect to Apple Notes like they connect to Noura?',
				answer:
					'Apple Notes offers built-in Apple Intelligence Writing Tools and audio summaries, with no official MCP server or public API for external agents. Noura exposes local noura mcp over its Rust services, lets external coding agents edit plain .md files directly on disk, and includes Orbs for scheduled and event-driven routines under signed Grants and Rule of Two checks.',
			},
			{
				question: 'How do I migrate notes from Apple Notes to Noura?',
				answer:
					'On macOS Tahoe, export your notes using File > Export To > Markdown (or use a bulk Markdown exporter for large folders), place the resulting .md files in a folder on your drive, and open that folder directly in Noura. Text, headings, and lists transfer cleanly; audio attachments and rich Apple Notes sketches need to be saved separately.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-apple-notes',
		title:
			'Noura vs Apple Notes : dossier Markdown vivant, multiplateforme et Orbs',
		metaTitle: 'Noura vs Apple Notes : Markdown, E2EE et Orbs | Noura',
		description:
			'Comparez Noura et Apple Notes (macOS Tahoe / iOS 26) : dossier Markdown vivant, Windows et Linux, chiffrement ADP, MCP, transcription locale et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Apple Notes sur macOS Tahoe et iOS 26 va bien plus loin que ne le disent les vieux comparatifs : il importe et exporte le Markdown, enregistre et transcrit l’audio avec les résumés Apple Intelligence et prend en charge le chiffrement de bout en bout via la Protection avancée des données iCloud. Noura s’adresse à celles et ceux qui veulent un dossier Markdown vivant sur disque, des applications natives sur Windows et Linux, une synchronisation libre sous licence MIT, des Tâches et Projets intégrés et des agents Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-apple-notes.webp',
			alt: 'Visuel comparatif Noura et Apple Notes présentant les icônes des deux applications côte à côte',
			caption:
				'Apple Notes mise sur son intégration macOS et iOS liée à iCloud. Noura range notes, tâches, projets, calendrier, transcriptions et mémoire d’agents en fichiers Markdown vivants dans un seul dossier.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'apple-notes-in-2026-and-its-limits',
				heading: 'Ce qu’Apple Notes fait bien en 2026 et là où il s’arrête',
				paragraphs: [
					'Apple Notes arrive préinstallé sur chaque Mac, iPhone et iPad, s’ouvre instantanément et couvre très bien la prise de notes quotidienne. Avec macOS Tahoe et iOS 26, Apple a comblé plusieurs lacunes connues. Vous pouvez désormais importer des fichiers .md, copier une sélection en Markdown et exporter une note via Fichier > Exporter vers > Markdown sur Mac ou le menu Partager sur iPhone et iPad. L’enregistrement audio intégré produit des transcriptions consultables avec résumés Apple Intelligence sur les appareils Apple Silicon compatibles, aux côtés de Notes mathématiques (Math Notes), de l’Apple Pencil, du scan de documents, des dossiers intelligents et des notes rapides.',
					'La confidentialité a aussi progressé dès qu’on active la Protection avancée des données (ADP) sur iCloud. Avec ADP, les notes synchronisées et leurs pièces jointes bénéficient d’un chiffrement de bout en bout dont les clés restent sur vos appareils Apple de confiance, en plus du verrouillage individuel par code ou mot de passe.',
					'Les limites viennent de l’architecture sous-jacente. Apple Notes conserve toujours votre bibliothèque dans une base interne propriétaire (NoteStore) synchronisée par iCloud. L’export Markdown reste une photo à sens unique qui aplatit ou omet les blocs audio et certaines pièces jointes. Hors matériel Apple, il n’existe aucune application native sur Windows, Linux ou Android : il faut se contenter d’iCloud.com dans un navigateur, sans mode hors ligne et avec des restrictions d’accès web dès qu’ADP est actif. Sur macOS Tahoe et iOS 26, les grandes bibliothèques de plusieurs milliers de notes rencontrent aussi des accrocs de tableaux et d’indexation.',
				],
				figure: {
					src: '/blog/apps/apple-notes.webp',
					alt: 'Fenêtre macOS d’Apple Notes affichant la barre latérale Dossiers, la barre d’outils et l’éditeur Math Notes',
					caption:
						'Apple Notes sur macOS avec sa barre latérale Dossiers, sa barre d’outils et son éditeur Math Notes.',
					width: 1392,
					height: 988,
				},
			},
			{
				id: 'live-markdown-folder-vs-export',
				heading: 'Un dossier Markdown vivant face à l’export à sens unique',
				paragraphs: [
					'Exporter une note en Markdown sert surtout le jour où l’on veut quitter une application. Travailler dans un dossier Markdown vivant change le quotidien. Noura enregistre notes, tâches, fiches de projet, événements de calendrier, transcriptions de réunions et conversations IA en fichiers .md ordinaires dans un seul dossier sur votre disque.',
					'Comme ce dossier fait foi, VS Code, Neovim, Git, rsync et vos agents de code locaux lisent et modifient les fichiers en direct pendant que Noura tourne. Les notes inchangées restent identiques octet pour octet à l’ouverture et à la fermeture, et des identifiants stables survivent aux déplacements et renommages dans Noura ou dans le Finder.',
					'Noura s’appuie bien sur SQLite pour la recherche plein texte, mais strictement hors du dossier de travail comme simple cache jetable. Supprimez chaque fichier index.sqlite sur disque et Noura reconstruit exactement le même espace à partir de vos fichiers Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque note, tâche, fiche de projet, entrée de calendrier et transcription dans Noura correspond à un fichier Markdown ordinaire dans votre dossier.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-calendar-and-offline-transcription',
				heading:
					'Tâches, Projets, Calendrier et transcription hors ligne multiplateforme',
				paragraphs: [
					'Apple Notes propose de simples listes à cocher dans les notes, tandis que les tâches structurées, les tableaux de projet et les horaires éparpillent votre travail entre Rappels, Calendrier et des applications tierces. Apple Notes n’offre non plus ni système d’extensions ni API publique au-delà des Raccourcis Apple et d’AppleScript.',
					'Noura repose sur un noyau Rust natif léger (construit avec egui via eframe) qui gère les fichiers locaux, la recherche, l’éditeur Markdown visuel et le moteur vocal local. Chaque module au-delà des notes est une extension WebAssembly optionnelle et remplaçable dans Wasmtime, soumise aux mêmes permissions que les extensions tierces en Rust ou TypeScript. Activez uniquement ce qui sert dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Tâches offre les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Toutes (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets organise les chantiers en vues Tableau (Board), Liste (List) et Fichiers (Files) dans le même dossier Markdown.',
					'Calendrier affiche des grilles mois, semaine et jour avec vos tâches datées sans synchroniser une autre application.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système hors ligne sur macOS, Windows et Linux, puis écrivent une note Markdown propre dans votre dossier sans envoi infonuagique ni exigence Apple Silicon.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Extension native Tâches de Noura affichant les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes dans l’application Rust',
					caption:
						'Noura Tâches fonctionne comme une extension WebAssembly intégrée avec des vues natives adossées à des fichiers Markdown.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-and-mcp-vs-apple-intelligence',
				heading: 'Agents Orbs et MCP local face à Apple Intelligence',
				paragraphs: [
					'Apple Intelligence propose des outils d’écriture, de relecture et de résumé de transcriptions bien intégrés sur les appareils Apple récents. Apple Notes n’expose toutefois aucune API publique ni serveur MCP pour des agents externes comme Claude Code ou Cursor, et Apple Intelligence attend une action manuelle dans une note ouverte.',
					'En 2026, l’usage des agents s’est déplacé vers des routines persistantes qui gardent une mémoire d’une session à l’autre et tournent sur horaire ou sur événement. Beaucoup hésitent aujourd’hui entre maintenir un démon local bricolé comme OpenClaw sur leur poste ou confier fichiers et accès à des machines virtuelles hébergées comme Claude Duet, Grok Bot, Meta Muse ou Manus. Lorsque Manus a dû effacer des mois de données utilisateurs en 2026 lors du dénouement de son rachat par Meta, le risque de laisser sa mémoire de travail sur la VM d’un éditeur est apparu clairement.',
					'Noura place ces agents persistants dans votre dossier Markdown local avec les Orbs. Un Orb se décrit dans un fichier Markdown ordinaire, enregistre sa mémoire à long terme en Markdown à côté de vos notes et se déclenche à la demande, selon un horaire ou sur un événement du dossier (par exemple dès qu’une transcription de réunion se termine).',
					'Le contrôle des permissions vit dans le noyau Rust plutôt que dans un prompt. Des autorisations signées par appareil (Grants) limitent les dossiers, outils et hôtes réseau accessibles à chaque Orb. Dès qu’une exécution lit une source externe non fiable (web, édition partagée ou retour d’outil), Noura applique la règle de deux (Rule of Two) et suspend tout appel sortant avant qu’un texte de votre dossier ne quitte l’ordinateur. Les Orbs fonctionnent avec vos clés API (BYOK), une connexion ChatGPT Plus/Pro ou des modèles locaux Ollama, tandis que les agents externes se branchent via noura mcp en local ou modifient le dossier directement.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface IA et Orbs de Noura travaillant directement sur les fichiers Markdown locaux sous contrôle de permissions explicites',
					caption:
						'Les Orbs de Noura exécutent des routines planifiées ou déclenchées sur votre dossier Markdown avec Grants signés et règle de deux.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-icloud-pricing-and-platforms',
				heading: 'Chiffrement, tarifs iCloud et réalité multiplateforme',
				paragraphs: [
					'Apple Notes offre un vrai chiffrement de bout en bout une fois la Protection avancée des données (ADP) activée sur iCloud, tout en restant lié à un identifiant Apple et aux serveurs iCloud, avec un accès web restreint sur iCloud.com. Noura chiffre chaque octet synchronisé sur votre appareil avant l’envoi par défaut afin que le serveur ne stocke que des données chiffrées. L’application de bureau et le serveur de synchronisation officiel sont publiés sous licence MIT, ce qui permet d’auto-héberger la synchronisation chiffrée sur SQLite ou PostgreSQL gratuitement.',
					'Les deux outils démarrent à 0 $, avec des limites différentes. Apple Notes n’a aucun frais d’application, mais chaque note, scan PDF et enregistrement audio partage les 5 Go gratuits d’iCloud avec Photos, Mail, iCloud Drive et les sauvegardes iPhone. Ce plafond de 5 Go se remplit vite et pousse vers iCloud+ à 0,99 $/mois (50 Go), 2,99 $/mois (200 Go) ou 9,99 $/mois (2 To).',
					'L’application de bureau Rust de Noura est gratuite, libre sous licence MIT et illimitée hors ligne sans compte. Pour la synchronisation chiffrée hébergée, Noura propose Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois en annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres), en plus de l’auto-hébergement MIT gratuit.',
					'La couverture des plateformes reste la séparation la plus nette. Apple Notes excelle sur macOS, iOS et iPadOS, mais se limite à une version web allégée sur Windows ou Linux sans application Android native. Noura propose aujourd’hui des applications natives en Rust sur macOS, Windows et Linux, tandis que les versions iOS et Android suivent sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs Apple Notes',
				paragraphs: [
					'Apple Notes reste difficile à battre pour la prise de notes rapide dans un environnement 100 % Apple. Noura vise les utilisateurs qui veulent des fichiers Markdown portables, un bureau natif multiplateforme, une synchronisation libre et des agents programmables.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Apple Notes'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT libre (application de bureau et serveur de synchro)',
							'Code fermé, intégré aux systèmes Apple',
						],
						[
							'Format de stockage',
							'Dossier Markdown (.md) vivant sur disque ; cache SQLite externe jetable',
							'Base NoteStore SQLite/Core Data propriétaire ; import/export via Fichier > Exporter vers > Markdown',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe et diffs Git propres ; fichiers inchangés identiques octet pour octet',
							'Pas d’édition directe en .md ; l’export crée une copie qui omet les blocs audio',
						],
						[
							'Chiffrement et synchro',
							'Synchro E2EE zéro-connaissance par défaut ou serveur MIT auto-hébergé (SQLite/PostgreSQL)',
							'Synchro iCloud ; E2EE complet avec Protection avancée des données (ADP), lié à un compte Apple',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité ; E2EE hébergée dès 0 $ (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus ; 0 $ auto-hébergé',
							'App gratuite ; 5 Go iCloud partagés ; iCloud+ 0,99 $/mois (50 Go), 2,99 $/mois (200 Go), 9,99 $/mois (2 To)',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm natives : Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes), Projets (Tableau, Liste, Fichiers), Calendrier',
							'Listes à cocher simples dans les notes ; tâches et horaires répartis dans Rappels et Calendrier',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne en Markdown sur macOS, Windows et Linux',
							'Enregistrement audio, transcriptions consultables et résumés Apple Intelligence sur appareils Apple compatibles',
						],
						[
							'Extensibilité et API',
							'Extensions WebAssembly isolées (SDK Rust ou TypeScript) + noura mcp local',
							'Aucun système d’extensions, pas d’API publique ni de serveur MCP (Raccourcis / AppleScript seulement)',
						],
						[
							'IA et agents durables',
							'Chat IA, noura mcp local et Orbs (mémoire Markdown, horaires/événements, Grants, règle de deux ; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Outils d’écriture et résumés Apple Intelligence dans la note ; aucun agent autonome',
						],
						[
							'Plateformes de bureau',
							'Applications Rust natives sur macOS, Windows et Linux',
							'macOS natif uniquement ; interface web iCloud.com allégée sur Windows et Linux',
						],
						[
							'Mobile et stylet',
							'Applications iOS et Android sur la feuille de route',
							'Applications iOS et iPadOS natives avec Apple Pencil, Math Notes et scan de documents',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon de travailler',
				paragraphs: [
					'Gardez Apple Notes si vous travaillez uniquement sur Mac, iPhone et iPad, utilisez l’Apple Pencil, Math Notes ou le scan de documents et voulez une synchronisation iOS et iPadOS immédiate aujourd’hui.',
					'Choisissez Noura si vous voulez des fichiers Markdown vivants pour Git et vos éditeurs habituels, des applications de bureau natives sur macOS, Windows et Linux, du code libre sous licence MIT avec synchronisation E2EE auto-hébergeable, Tâches, Projets et Calendrier intégrés, la transcription hors ligne sur tout ordinateur et des agents Orbs encadrés par des Grants et un serveur MCP local.',
					'Pour essayer Noura sur vos notes actuelles, exportez un dossier depuis Apple Notes sur macOS Tahoe via Fichier > Exporter vers > Markdown, ouvrez ce dossier dans Noura et activez vos modules dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'macOS Tahoe et iOS 26 ont ajouté l’import/export Markdown, la transcription audio et le chiffrement E2EE via ADP à Apple Notes, mais vos notes restent stockées dans la base propriétaire NoteStore plutôt que dans un dossier .md vivant.',
			'Apple Notes n’a ni applications natives Windows, Linux ou Android, ni API publique ni serveur MCP ; Noura tourne nativement en Rust sur macOS, Windows et Linux sous licence MIT avec accès direct Git/éditeur et synchro E2EE auto-hébergeable gratuitement.',
			'Noura réunit des fichiers Markdown ordinaires avec des extensions WebAssembly optionnelles pour Tâches, Projets, Calendrier, transcription hors ligne et agents Orbs encadrés par Grants signés et règle de deux.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Bear',
				href: '/fr/blog/noura-vs-bear/',
			},
			{
				label: 'Noura vs Craft',
				href: '/fr/blog/noura-vs-craft/',
			},
			{
				label: 'Noura vs Obsidian',
				href: '/fr/blog/noura-vs-obsidian/',
			},
			{
				label: 'Meilleures alternatives à Obsidian',
				href: '/fr/blog/best-obsidian-alternatives/',
			},
		],
		faqs: [
			{
				question:
					'Apple Notes prend-il en charge le Markdown sur macOS Tahoe et iOS 26 ?',
				answer:
					'Oui. macOS Tahoe et iOS 26 ont ajouté l’import Markdown, la copie en Markdown et Fichier > Exporter vers > Markdown. Apple Notes continue toutefois de stocker votre bibliothèque active dans sa base interne NoteStore : l’export crée une copie séparée au lieu de laisser Git, VS Code ou des agents locaux éditer vos notes en direct comme dans Noura.',
			},
			{
				question:
					'Comment la Protection avancée des données d’Apple Notes se compare-t-elle au E2EE de Noura ?',
				answer:
					'Activer la Protection avancée des données (ADP) chiffre Apple Notes de bout en bout avec des clés liées à vos appareils Apple, tout en dépendant d’un identifiant Apple et en limitant l’accès web iCloud.com. Noura active le chiffrement zéro-connaissance par défaut sur ses forfaits hébergés (dès 0 $ pour 100 Mo) et permet d’auto-héberger son serveur MIT sur SQLite ou PostgreSQL.',
			},
			{
				question:
					'Peut-on utiliser Apple Notes nativement sur Windows, Linux ou Android ?',
				answer:
					'Non. Apple Notes propose des applications natives uniquement sur macOS, iOS et iPadOS. Sur Windows et Linux, il faut passer par iCloud.com sans mode hors ligne, et Android n’a pas d’application native. Noura propose aujourd’hui des applications Rust natives sur macOS, Windows et Linux, avec iOS et Android sur la feuille de route.',
			},
			{
				question:
					'Des agents IA ou serveurs MCP peuvent-ils se connecter à Apple Notes comme à Noura ?',
				answer:
					'Apple Notes propose les outils d’écriture et résumés audio d’Apple Intelligence, sans serveur MCP officiel ni API publique pour les agents externes. Noura expose noura mcp en local sur ses services Rust, laisse les agents de code modifier les fichiers .md directement sur disque et inclut les Orbs pour des routines planifiées ou déclenchées sous Grants signés et règle de deux.',
			},
			{
				question: 'Comment migrer ses notes d’Apple Notes vers Noura ?',
				answer:
					'Sur macOS Tahoe, exportez vos notes via Fichier > Exporter vers > Markdown (ou utilisez un outil d’export Markdown en lot pour un grand volume), placez les fichiers .md dans un dossier sur votre disque et ouvrez ce dossier directement dans Noura. Le texte, les titres et les listes suivent proprement ; les enregistrements audio et croquis Apple Notes doivent être sauvegardés à part.',
			},
		],
	},
	es: {
		slug: 'noura-vs-apple-notes',
		title:
			'Noura vs. Apple Notes: carpetas Markdown vivas, apps multiplataforma y Orbs',
		metaTitle: 'Noura vs. Apple Notes: Markdown plano, E2EE y Orbs | Noura',
		description:
			'Compara Noura y Apple Notes (macOS Tahoe / iOS 26): carpetas Markdown vivas frente a exportación, apps para Windows y Linux, cifrado ADP, MCP, transcripción y Orbs.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Apple Notes en macOS Tahoe e iOS 26 hace mucho más de lo que reconocen las comparativas antiguas: ya importa y exporta Markdown, graba y transcribe audio con resúmenes de Apple Intelligence y ofrece cifrado de extremo a extremo mediante Protección de datos avanzada de iCloud. Noura sigue otro camino para quienes prefieren una carpeta de archivos Markdown vivos en el disco, aplicaciones nativas para Windows y Linux, sincronización autoalojable bajo licencia MIT, Tareas y Proyectos integrados y agentes autónomos Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-apple-notes.webp',
			alt: 'Gráfico comparativo de Noura y Apple Notes con los íconos de ambas aplicaciones lado a lado',
			caption:
				'Apple Notes combina integración directa en macOS e iOS con almacenamiento en iCloud. Noura guarda notas, tareas, proyectos, eventos de calendario, transcripciones y memoria de agentes como archivos Markdown vivos en una sola carpeta.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'apple-notes-in-2026-and-its-limits',
				heading: 'Lo que Apple Notes hace bien en 2026 y dónde se queda corto',
				paragraphs: [
					'Apple Notes viene preinstalado en cada Mac, iPhone y iPad, abre al instante y cubre bien la toma de notas diaria. Con macOS Tahoe e iOS 26, Apple cerró varias brechas históricas. Ahora puedes importar archivos .md directamente, copiar selecciones con formato como Markdown y exportar notas individuales desde Archivo > Exportar a > Markdown en Mac o desde el menú Compartir en iPhone y iPad. La grabación de audio integrada genera transcripciones con búsqueda y resúmenes de Apple Intelligence en dispositivos Apple Silicon compatibles, junto con Notas matemáticas, escritura a mano con Apple Pencil, escaneo de documentos, carpetas inteligentes y Nota rápida en todo el sistema.',
					'La privacidad también mejoró para quienes activan la Protección de datos avanzada (ADP) de Apple en iCloud. Con ADP activo, las notas sincronizadas y sus adjuntos usan cifrado de extremo a extremo con claves guardadas en tus dispositivos Apple de confianza, además del bloqueo por nota con código del dispositivo o contraseña personalizada.',
					'El límite aparece debajo de la interfaz. Apple Notes sigue guardando tu biblioteca en una base de datos interna propietaria (NoteStore) sincronizada mediante iCloud. Exportar a Markdown genera una copia estática en un solo sentido donde los bloques de audio y ciertos adjuntos se aplanan o se pierden, y editar el archivo exportado nunca actualiza Apple Notes. Fuera del hardware de Apple siguen sin existir apps nativas para Windows, Linux o Android; dependes del editor web recortado de iCloud.com, sin modo sin conexión y con restricciones de acceso web cuando ADP está activado. Quienes manejan miles de notas en macOS Tahoe e iOS 26 también siguen encontrando fallos de formato en tablas e indexación lenta.',
				],
				figure: {
					src: '/blog/apps/apple-notes.webp',
					alt: 'Ventana de Apple Notes en macOS mostrando la barra lateral de Carpetas, la barra de herramientas y el editor de Notas matemáticas',
					caption:
						'Apple Notes en macOS con su barra lateral de Carpetas, barra de formato y editor de Notas matemáticas.',
					width: 1392,
					height: 988,
				},
			},
			{
				id: 'live-markdown-folder-vs-export',
				heading: 'Una carpeta Markdown viva frente a una exportación de un solo sentido',
				paragraphs: [
					'Exportar una nota a Markdown sirve cuando decides dejar una aplicación. Trabajar directamente sobre una carpeta Markdown viva cambia tu rutina diaria. Noura guarda notas, tareas, fichas de proyecto, eventos de calendario, transcripciones de reuniones y conversaciones de IA como archivos .md comunes dentro de una sola carpeta en tu disco.',
					'Como la carpeta misma es la fuente principal, VS Code, Neovim, Git, rsync y tus agentes locales de programación pueden leer y editar archivos directamente mientras Noura sigue abierto. Las notas sin cambios se mantienen idénticas byte por byte al abrirse y cerrarse, y los identificadores estables sobreviven a movimientos y cambios de nombre en Noura o en Finder.',
					'Noura utiliza SQLite para búsquedas rápidas de texto completo, pero estrictamente fuera de tu carpeta de trabajo, como una caché desechable. Si borras todos los archivos index.sqlite del disco, Noura reconstruye el mismo estado exacto a partir de tus archivos Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando carpetas Markdown junto a una nota abierta en el editor nativo en Rust',
					caption:
						'Cada nota, tarea, ficha de proyecto, entrada de calendario y transcripción en Noura vive como un archivo Markdown común en una carpeta de tu disco.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-calendar-and-offline-transcription',
				heading:
					'Tareas, Proyectos, Calendario y transcripción sin conexión en cualquier escritorio',
				paragraphs: [
					'Apple Notes ofrece listas de verificación simples dentro de una nota, pero llevar tareas, tableros de proyecto y horarios te obliga a repartir tu trabajo entre Recordatorios, Calendario de Apple y herramientas de terceros. Tampoco tiene arquitectura de plugins ni una API pública más allá de Atajos de Apple y AppleScript.',
					'Noura mantiene un núcleo nativo en Rust ligero (construido con egui sobre eframe) para archivos locales, búsqueda, el editor Markdown visual y el motor de voz local. Todo lo que va más allá de las notas funciona como un plugin WebAssembly opcional y reemplazable en Wasmtime, bajo el mismo límite de permisos que usan los plugins de terceros en Rust o TypeScript. Activa solo lo que cada carpeta necesita en Ajustes > Complementos:',
				],
				bullets: [
					'Tareas ofrece las vistas Hoy, Próximos 7 días, Todas y Mis listas, con fechas de vencimiento, prioridades y enlaces directos a tus notas.',
					'Proyectos organiza el trabajo en varios pasos mediante vistas de Tablero, Lista y Archivos dentro de la misma carpeta Markdown.',
					'Calendario muestra cuadrículas de mes, semana y día junto a tus tareas con fecha, sin sincronizar una app aparte.',
					'Dictado y Transcripción de reuniones capturan el micrófono o el audio del sistema sin conexión en macOS, Windows y Linux, y escriben transcripciones limpias en Markdown directo en tu carpeta, sin subir nada a la nube ni requerir Apple Silicon.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Plugin nativo de Tareas de Noura mostrando las vistas Hoy, Próximos 7 días, Todas y Mis listas dentro de la app de escritorio en Rust',
					caption:
						'Noura Tareas funciona como un plugin WebAssembly integrado con vistas nativas respaldadas por archivos Markdown comunes.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-and-mcp-vs-apple-intelligence',
				heading: 'Agentes Orbs y MCP local frente a Apple Intelligence',
				paragraphs: [
					'Apple Intelligence suma herramientas útiles de escritura, corrección y resúmenes de transcripciones en equipos Apple recientes. Aun así, Apple Notes no expone una API pública ni un servidor MCP para agentes externos como Claude Code o Cursor, y Apple Intelligence espera a que selecciones texto o pulses Resumir dentro de una nota abierta.',
					'En 2026, el trabajo diario con agentes pasó a rutinas persistentes que conservan memoria entre sesiones y se ejecutan según horarios o eventos del espacio de trabajo. Hoy la mayoría tiene que elegir entre mantener por su cuenta un demonio local como OpenClaw o entregar archivos y credenciales a máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus. Cuando Manus tuvo que borrar meses de datos de usuarios durante el cierre de su adquisición por Meta en 2026, quedó claro el riesgo de dejar tu memoria de trabajo en la máquina virtual de un proveedor.',
					'Noura lleva los agentes persistentes directo a tu carpeta Markdown local mediante Orbs. Un Orb es un archivo Markdown común con instrucciones, guarda su memoria a largo plazo en Markdown junto a tus notas y se ejecuta bajo demanda, por horario o cuando ocurre un evento (por ejemplo, en cuanto termina de escribirse una transcripción de reunión en el disco).',
					'Los controles de seguridad viven en el entorno de ejecución en Rust en lugar de confiar en la disciplina del prompt. Los Grants firmados por dispositivo restringen qué carpetas, herramientas y servidores de red puede tocar un Orb. Cada vez que una ejecución lee contenido no confiable de la web, una edición compartida o la respuesta de una herramienta, Noura aplica la Regla de dos (Rule of Two) y pausa las peticiones salientes antes de que texto de tu espacio de trabajo salga del equipo. Los Orbs funcionan con claves API propias (BYOK), inicio de sesión de ChatGPT Plus/Pro o modelos locales de Ollama, mientras que agentes externos se conectan mediante noura mcp en local sobre los mismos servicios en Rust o editan la carpeta Markdown directamente.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat de IA y Orbs de Noura trabajando directamente sobre archivos Markdown locales bajo permisos explícitos',
					caption:
						'Los Orbs de Noura ejecutan rutinas programadas y por eventos directo en tu carpeta Markdown bajo Grants firmados y controles salientes de la Regla de dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-icloud-pricing-and-platforms',
				heading: 'Cifrado, precios de iCloud y realidad multiplataforma',
				paragraphs: [
					'Apple Notes ofrece cifrado de extremo a extremo real cuando activas Protección de datos avanzada en iCloud, aunque la sincronización sigue atada a una cuenta de Apple y a la infraestructura de Apple, y ADP limita el acceso web en iCloud.com. Noura cifra cada byte sincronizado en tu dispositivo antes de subirlo por defecto, de modo que el servidor solo almacena texto cifrado. Tanto la app de escritorio como el servidor de sincronización tienen licencia MIT, así que puedes autoalojar sincronización cifrada en SQLite o PostgreSQL sin costo de licencia.',
					'Ambas aplicaciones empiezan gratis, con techos distintos. Apple Notes no cobra por la app, pero cada nota sincronizada, documento escaneado y grabación de voz comparte los 5 GB gratuitos de iCloud con Fotos, Mail, iCloud Drive y las copias de seguridad del iPhone. Esos 5 GB se llenan rápido y empujan a contratar iCloud+ por $0.99/mes (50 GB), $2.99/mes (200 GB) o $9.99/mes (2 TB).',
					'La aplicación nativa en Rust de Noura es gratuita, de código abierto bajo licencia MIT e ilimitada sin conexión y sin cuenta. Si quieres sincronización alojada con cifrado de extremo a extremo, Noura ofrece Free ($0, 100 MB, 1 espacio de trabajo, hasta 4 miembros), Standard ($4/mes facturado anual o $5 mensual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual o $10 mensual, 10 GB, 10 espacios de trabajo, hasta 20 miembros), además de autoalojamiento MIT por $0.',
					'El soporte de plataformas marca la división más clara. Apple Notes brilla en macOS, iOS y iPadOS, pero en Windows o Linux solo ofrece una versión web recortada y no tiene app nativa para Android. Noura ya cuenta con apps nativas en Rust para macOS, Windows y Linux, mientras que los clientes para iOS y Android siguen en la hoja de ruta.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa lado a lado: Noura vs. Apple Notes',
				paragraphs: [
					'Apple Notes es difícil de superar para tomar notas rápidas dentro del ecosistema Apple. Noura está pensado para quienes buscan archivos Markdown portables, apps de escritorio multiplataforma, sincronización de código abierto y agentes programables.',
				],
				table: {
					headers: ['Criterio', 'Noura', 'Apple Notes'],
					rows: [
						[
							'Licencia y código',
							'Código abierto MIT (app de escritorio y servidor de sincronización)',
							'Código cerrado, incluido en sistemas operativos de Apple',
						],
						[
							'Formato de almacenamiento',
							'Carpeta Markdown (.md) viva en disco; caché SQLite externa desechable',
							'Base propietaria NoteStore SQLite/Core Data; importación y exportación vía Archivo > Exportar a > Markdown',
						],
						[
							'Editores externos y Git',
							'Edición directa en vivo y diffs limpios en Git; archivos sin cambios idénticos byte por byte',
							'Sin edición directa en carpeta .md; exportar crea una copia que pierde bloques de audio',
						],
						[
							'Cifrado y sincronización',
							'Sincronización E2EE de conocimiento cero por defecto o servidor MIT autoalojado (SQLite/PostgreSQL)',
							'Sincronización iCloud; E2EE completo al activar Protección de datos avanzada (ADP), ligado a Apple ID',
						],
						[
							'Precios en 2026',
							'Escritorio gratuito ilimitado; E2EE alojado $0 Free (100 MB), $4/mes anual Standard, $8/mes anual Plus; $0 autoalojado',
							'App gratuita; 5 GB de iCloud compartidos gratis; iCloud+ $0.99/mes (50 GB), $2.99/mes (200 GB), $9.99/mes (2 TB)',
						],
						[
							'Tareas, Proyectos y Calendario',
							'Plugins Wasm integrados: Tareas (Hoy, Próximos 7 días, Todas, Mis listas), Proyectos (Tablero, Lista, Archivos), Calendario',
							'Listas simples dentro de notas; tareas y horarios viven en las apps separadas Recordatorios y Calendario',
						],
						[
							'Voz y transcripción',
							'Dictado y Transcripción de reuniones sin conexión a Markdown en macOS, Windows y Linux',
							'Grabación de audio, transcripciones con búsqueda y resúmenes de Apple Intelligence en equipos Apple compatibles',
						],
						[
							'Extensibilidad y API',
							'Plugins WebAssembly aislados (SDK en Rust o TypeScript) + noura mcp local',
							'Sin sistema de plugins, sin API pública ni servidor MCP (solo Atajos y AppleScript)',
						],
						[
							'IA y agentes persistentes',
							'Chat de IA integrado, noura mcp local y Orbs (memoria Markdown, horarios/eventos, Grants, Regla de dos; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Herramientas de escritura y resúmenes de transcripciones de Apple Intelligence; sin agentes autónomos',
						],
						[
							'Plataformas de escritorio',
							'Apps nativas en Rust para macOS, Windows y Linux',
							'Solo macOS nativo; interfaz web recortada en iCloud.com para Windows y Linux',
						],
						[
							'Móvil y lápiz óptico',
							'Clientes para iOS y Android en la hoja de ruta',
							'Apps nativas para iOS y iPadOS con Apple Pencil, Notas matemáticas y escaneo de documentos',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Qué app encaja con tu forma de trabajar',
				paragraphs: [
					'Quédate en Apple Notes si trabajas solo en Mac, iPhone y iPad, usas Apple Pencil, Notas matemáticas o escaneo de documentos y necesitas sincronización inmediata en iOS y iPadOS hoy mismo.',
					'Elige Noura si quieres archivos Markdown vivos en una carpeta para Git y editores externos, apps nativas de escritorio en macOS, Windows y Linux, código abierto MIT con sincronización E2EE autoalojable, Tareas, Proyectos y Calendario integrados, transcripción de reuniones sin conexión en cualquier escritorio y agentes Orbs con Grants y MCP local.',
					'Para probar Noura con tus notas actuales, exporta una carpeta desde Apple Notes en macOS Tahoe usando Archivo > Exportar a > Markdown, abre esa carpeta directamente en Noura y activa los plugins que quieras en Ajustes > Complementos.',
				],
			},
		],
		takeaways: [
			'macOS Tahoe e iOS 26 añadieron importación y exportación Markdown, transcripción de audio y cifrado E2EE mediante ADP a Apple Notes, pero tus notas siguen dentro de la base propietaria NoteStore en vez de una carpeta .md viva.',
			'Apple Notes no tiene apps nativas para Windows, Linux o Android ni API pública o servidor MCP; Noura corre de forma nativa en Rust sobre macOS, Windows y Linux bajo licencia MIT, con acceso directo para Git/editores y sincronización E2EE autoalojable por $0.',
			'Noura combina almacenamiento en Markdown plano con plugins WebAssembly opcionales para Tareas, Proyectos, Calendario, transcripción sin conexión y agentes persistentes Orbs regulados por Grants firmados y la Regla de dos.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Bear',
				href: '/es/blog/noura-vs-bear/',
			},
			{
				label: 'Noura vs. Craft',
				href: '/es/blog/noura-vs-craft/',
			},
			{
				label: 'Noura vs. Obsidian',
				href: '/es/blog/noura-vs-obsidian/',
			},
			{
				label: 'Mejores alternativas a Obsidian',
				href: '/es/blog/best-obsidian-alternatives/',
			},
		],
		faqs: [
			{
				question:
					'¿Apple Notes soporta Markdown en macOS Tahoe e iOS 26?',
				answer:
					'Sí. macOS Tahoe e iOS 26 incorporaron importación nativa de Markdown, Copiar como Markdown y Archivo > Exportar a > Markdown. Aun con la exportación, Apple Notes sigue guardando tu biblioteca activa en su base interna NoteStore, por lo que exportar crea una copia aparte en lugar de dejar que Git, VS Code o agentes locales editen tus notas directamente como en Noura.',
			},
			{
				question:
					'¿Cómo se compara la Protección de datos avanzada de Apple Notes con el E2EE de Noura?',
				answer:
					'Activar Protección de datos avanzada (ADP) de iCloud da a Apple Notes cifrado de extremo a extremo completo con claves en tus dispositivos Apple, pero sigue atado a un Apple ID y restringe el acceso web en iCloud.com. Noura activa cifrado E2EE de conocimiento cero por defecto en sus planes alojados (desde $0 por 100 MB) y te permite autoalojar su servidor MIT en SQLite o PostgreSQL.',
			},
			{
				question:
					'¿Puedo usar Apple Notes de forma nativa en Windows, Linux o Android?',
				answer:
					'No. Apple Notes solo tiene apps nativas en macOS, iOS y iPadOS. En Windows y Linux dependes del editor web recortado de iCloud.com sin acceso sin conexión, y Android no tiene aplicación nativa. Noura ofrece hoy apps nativas en Rust para macOS, Windows y Linux, con iOS y Android en la hoja de ruta.',
			},
			{
				question:
					'¿Pueden los agentes de IA o servidores MCP conectarse a Apple Notes igual que a Noura?',
				answer:
					'Apple Notes incluye herramientas de escritura y resúmenes de audio de Apple Intelligence, sin servidor MCP oficial ni API pública para agentes externos. Noura expone noura mcp local sobre sus servicios en Rust, deja que agentes externos editen archivos .md directo en disco e integra Orbs para rutinas programadas y por eventos con Grants firmados y controles de la Regla de dos.',
			},
			{
				question: '¿Cómo migro mis notas de Apple Notes a Noura?',
				answer:
					'En macOS Tahoe, exporta tus notas con Archivo > Exportar a > Markdown (o usa un exportador masivo a Markdown para carpetas grandes), coloca los archivos .md en una carpeta de tu disco y ábrela directamente en Noura. El texto, los encabezados y las listas pasan limpios; los adjuntos de audio y bocetos de Apple Notes deben guardarse por separado.',
			},
		],
	},
};
