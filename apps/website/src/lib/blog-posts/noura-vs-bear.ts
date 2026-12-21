import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-bear',
		title:
			'Noura vs. Bear: Plain Markdown Folders, Open Source, and Orbs Beyond SQLite',
		metaTitle: 'Noura vs. Bear: Plain Markdown Files, E2EE & Orbs | Noura',
		description:
			'Compare Noura and Bear (2.8–2.9 + Bear Web) on plain Markdown folders vs. SQLite/CloudKit, MIT open source, encryption, pricing, Tasks, Calendar, and Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Bear earned its devoted following with crisp Apple-native typography, nested tags, and a fast Markdown editor, and 2026 brought BearCLI, an official MCP server, tag Workspaces, Mermaid diagrams, and Bear Web. Noura takes a different approach: plain Markdown files in one folder you own, MIT open-source Rust apps for macOS, Windows, and Linux, full zero-knowledge sync, built-in Tasks, Projects, Calendar, offline transcription, and autonomous Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-bear.webp',
			alt: 'Noura vs. Bear comparison graphic showing the Noura and Bear app icons side by side',
			caption:
				'Bear focuses on polished Apple Markdown notes backed by SQLite and CloudKit. Noura stores notes, tasks, projects, calendar entries, transcripts, and agent memory as plain Markdown files in one folder.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'bear-strengths-in-2026-and-storage-limits',
				heading: 'What Bear shipped in 2026 and where its architecture stops',
				paragraphs: [
					'Bear remains one of the best-crafted writing apps on macOS, iOS, and iPadOS. Its Panda Markdown editor hides syntax cleanly while keeping headings, tables, folding sections, backlinks, and nested #tags/subtags responsive even across large personal libraries. Sketching with Apple Pencil and exporting to Markdown, TextBundle, HTML, DOCX, or PDF all work cleanly.',
					'Shiny Frog also shipped major upgrades throughout 2026. Bear 2.8 added BearCLI, a Claude Connector, and an official MCP server so developers and external assistants can query and edit Bear notes. Bear 2.9 introduced tag Workspaces (turning any tag into a focused workspace view) alongside Mermaid diagram rendering. On November 24, 2026, Bear Web finally opened browser access for Bear Pro subscribers on Windows, Linux, and work machines.',
					'The structural limits still trace back to Bear’s storage and Apple-centric design. Bear is closed source and saves notes inside a local SQLite database synced through Apple CloudKit rather than plain .md files in a folder you own. Bear Web runs only in a browser, depends on a primary Apple device syncing through iCloud, and does not work when Apple’s Advanced Data Protection (ADP) is enabled. There are still no native Windows, Linux, or Android apps.',
				],
				figure: {
					src: '/blog/apps/bear.webp',
					alt: 'Bear macOS interface showing the nested tags sidebar, note list, and formatted Markdown note with a table and image',
					caption:
						'Bear on macOS showing its nested tags sidebar, note list, and formatted Markdown editor with a table and embedded image.',
					width: 1920,
					height: 1403,
				},
			},
			{
				id: 'plain-markdown-folder-vs-sqlite-cloudkit',
				heading: 'Plain Markdown files on disk vs. SQLite and CloudKit',
				paragraphs: [
					'Even with BearCLI and Bear’s MCP server, external tools still speak to Bear through its database interface or rely on an export step. You cannot open a live Bear library in VS Code or Neovim, track changes in Git, or point a local script at a folder of .md notes without syncing or exporting first.',
					'Noura flips that relationship. Every note, task, project brief, calendar entry, meeting transcript, and AI chat lives as an ordinary .md file inside one folder on your disk. Unchanged files stay byte-for-byte identical when opened and closed, and stable object IDs survive moves and renames inside Noura or your file manager.',
					'Noura still maintains a local SQLite index for instant full-text search, strictly outside your workspace folder as a disposable cache. Delete every index.sqlite file on disk and Noura rebuilds the exact same state from your Markdown files.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every note, task, project brief, calendar item, and transcript in Noura maps to an ordinary Markdown file on disk.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-calendar-transcription-and-plugins',
				heading:
					'Built-in Tasks, Projects, Calendar, offline transcription, and Wasm plugins',
				paragraphs: [
					'Bear keeps its scope tightly focused on notes. You can put Markdown checklists inside a note and group notes with tag Workspaces, yet Bear has no dedicated task manager, project board, calendar grid, offline meeting transcription, or third-party plugin runtime.',
					'Noura uses a small native Rust core (built with egui via eframe) for files, search, the WYSIWYG Markdown editor, and the local speech kernel. Every workflow beyond notes runs as an optional, replaceable WebAssembly plugin inside Wasmtime on the same capability boundary used by third-party Rust and TypeScript plugins. Toggle what each folder uses in Settings > Plugins:',
				],
				bullets: [
					'Tasks gives you Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links to workspace notes.',
					'Projects organizes larger work in Board, List, and Files views backed by the same Markdown folder.',
					'Calendar displays month, week, and day grids alongside dated tasks without third-party calendar glue.',
					'Dictation and Meeting Transcription capture microphone or system audio locally offline and write clean Markdown transcripts straight into your folder with zero cloud upload.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura desktop app showing the native Calendar plugin grid linked to workspace files and tasks',
					caption:
						'Noura Calendar runs as a first-party WebAssembly plugin with native month, week, and day views backed by plain Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-bear-mcp-and-cli',
				heading: 'Long-running Orbs agents vs. BearCLI and Bear’s MCP server',
				paragraphs: [
					'Bear 2.8 made Bear much friendlier to AI workflows by adding BearCLI, a Claude Connector, and an official MCP server. Those interfaces let external clients like Claude read, search, and update your Bear notes when you ask. Bear itself has no built-in AI chat and no runtime for autonomous scheduled agents.',
					'In 2026, everyday agent workflows have moved toward long-running routines that keep persistent memory and fire on schedules or workspace events. Right now many teams choose between babysitting a DIY local daemon like OpenClaw on their own machine or handing files and tokens to hosted cloud VMs like Claude Duet, Grok Bot, Meta Muse, and Manus. When Manus had to wipe months of user data during its 2026 Meta acquisition unwind, it showed the downside of leaving agent memory inside a vendor’s cloud VM.',
					'Noura builds persistent agents straight into your local Markdown folder through Orbs. An Orb is a plain Markdown file with instructions, keeps its memory as Markdown beside your notes, and runs on demand, on a schedule, or when a workspace event fires (for instance, right after a meeting transcript finishes).',
					'Guardrails are enforced by the Rust runtime rather than trusting a prompt to behave. Signed per-device Grants bound which folders, tools, and network hosts an Orb can reach. Whenever a run reads untrusted input from the web, a shared edit, or a tool output, Noura enforces the Rule of Two and pauses outbound calls before workspace text can leave your machine. Orbs support BYOK API keys, ChatGPT Plus/Pro sign-in, and local Ollama models, alongside local noura mcp over the same Rust services.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura Orbs run scheduled and event-driven routines directly on your Markdown folder under signed Grants and Rule of Two outbound checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-2026-pricing-and-platforms',
				heading: 'Encryption gaps, November 2026 pricing, and platforms',
				paragraphs: [
					'Bear syncs through Apple CloudKit, supports Apple’s Advanced Data Protection for CloudKit content, and offers password encryption on individual notes. Two encryption nuances matter in practice. First, even with ADP turned on, Bear intentionally leaves note titles and tag names outside strict ADP encryption so CloudKit and Bear can index and query them. Second, Bear Web does not support accounts with ADP enabled, forcing a choice between web access on Windows or Linux and Apple’s strictest iCloud encryption.',
					'Noura encrypts all synced workspace bytes on your device before upload by default so the sync server stores only ciphertext. Both the Rust desktop app and the official sync server are MIT open source, so you can self-host encrypted sync on SQLite or PostgreSQL at zero license cost with no Apple ID requirement.',
					'Pricing shifted with the Bear Web launch on November 24, 2026. Bear Free ($0) stays limited to one Apple device with no sync, no note encryption, and no Bear Web. New Bear Pro subscriptions cost $3.99/mo or $39.99/yr (including iCloud sync, Bear Web, themes, full exports, and individual note encryption), while legacy Bear Pro subscribers from before November 24, 2026 can stay grandfathered at $2.99/mo or $29.99/yr without Bear Web.',
					'Noura’s native Rust desktop app is free, MIT open source, and unlimited offline with no account required. Hosted end-to-end encrypted sync starts at Free ($0, 100 MB, 1 workspace, up to 4 members), Standard ($4/mo billed yearly or $5 monthly, 1 GB, up to 20 members), and Plus ($8/mo yearly or $10 monthly, 10 GB, 10 workspaces, up to 20 members), alongside free MIT self-hosting.',
					'On platforms, Bear gives you polished native macOS, iOS, and iPadOS apps plus Bear Web in a browser, with no native Windows, Linux, or Android apps. Noura ships native Rust desktop apps for macOS, Windows, and Linux today, while iOS and Android apps are still ahead on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. Bear',
				paragraphs: [
					'Both apps prize fast native performance and clean Markdown writing. They diverge on file storage, open-source licensing, encryption boundaries, platform coverage, and built-in workspace modules.',
				],
				table: {
					headers: ['Capability', 'Noura', 'Bear'],
					rows: [
						[
							'License & source',
							'MIT open source (desktop app and sync server)',
							'Closed source (Shiny Frog)',
						],
						[
							'Storage format',
							'Plain Markdown (.md) files in one folder; disposable external SQLite cache',
							'Local SQLite database synced over Apple CloudKit (exportable to Markdown/TextBundle)',
						],
						[
							'External editors & Git',
							'Direct live .md editing and clean Git diffs; unchanged files stay byte-for-byte identical',
							'No live .md folder editing; external workflows use BearCLI, MCP, or export',
						],
						[
							'Encryption & sync',
							'Default zero-knowledge E2EE hosted sync or MIT self-hosted server (SQLite/PostgreSQL)',
							'CloudKit sync + optional per-note lock; titles & tags stay outside ADP encryption; Bear Web disables ADP',
						],
						[
							'2026 pricing',
							'Free unlimited desktop; hosted E2EE $0 Free (100 MB), $4/mo yr Standard, $8/mo yr Plus; $0 self-host',
							'Free $0 (1 Apple device, no sync); Bear Pro $3.99/mo or $39.99/yr with Bear Web (legacy $2.99/mo or $29.99/yr without Bear Web)',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in Wasm plugins: Tasks (Today, Next 7 days, All, My lists), Projects (Board, List, Files), Calendar',
							'Markdown checklists inside notes and tag Workspaces; no Tasks, Projects, or Calendar views',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription into Markdown',
							'None built in',
						],
						[
							'Extensibility',
							'Sandboxed WebAssembly plugins (Rust or TypeScript SDK) on one capability boundary',
							'No plugin system (CLI, x-callback-url, Shortcuts, and MCP integrations only)',
						],
						[
							'AI, CLI & MCP',
							'Built-in AI chat, local noura mcp, and Orbs (Markdown memory, schedules/events, Grants, Rule of Two; BYOK, ChatGPT Plus/Pro, Ollama)',
							'BearCLI, Claude Connector, and official MCP server (Bear 2.8); no built-in AI chat or autonomous agents',
						],
						[
							'Diagrams & sketching',
							'Focused on Markdown workspace workflows; no Apple Pencil sketching or Mermaid renderer yet',
							'Mermaid diagrams (Bear 2.9), Apple Pencil sketching, folding sections, and custom themes',
						],
						[
							'Platforms',
							'Native Rust apps on macOS, Windows, and Linux (iOS & Android on roadmap)',
							'Native macOS, iOS, and iPadOS + Bear Web (browser-only via iCloud); no native Windows, Linux, or Android apps',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which workspace fits how you write',
				paragraphs: [
					'Stay with Bear if you write mainly on Mac, iPhone, and iPad, love nested tag Workspaces, Mermaid diagrams, and Apple Pencil sketching, and want mature iOS and iPadOS apps today.',
					'Choose Noura if you want live plain Markdown files in a folder for Git and external editors, MIT open-source desktop apps across macOS, Windows, and Linux, full zero-knowledge E2EE sync (hosted from $0 or self-hosted without unencrypted titles and tags), built-in Tasks, Projects, Calendar, and offline meeting transcription, sandboxed WebAssembly plugins, and Orbs agents.',
					'To test Noura with your Bear archive, export a tag or full library from Bear as Markdown (or TextBundle) into a folder on disk, open that folder directly in Noura, and toggle the modules you want in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'Bear 2.8–2.9 and Bear Web added BearCLI, an MCP server, tag Workspaces, Mermaid diagrams, and browser access, yet Bear remains closed source on SQLite + CloudKit with no native Windows, Linux, or Android apps.',
			'Even with Apple Advanced Data Protection, Bear keeps note titles and tags outside strict ADP encryption for indexing, and Bear Web does not support ADP; Noura encrypts all synced bytes client-side by default under an MIT desktop app and sync server.',
			'Noura pairs a live plain Markdown folder with optional WebAssembly plugins for Tasks, Projects, Calendar, offline transcription, and scheduled Orbs agents guarded by Grants and the Rule of Two.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Apple Notes',
				href: '/blog/noura-vs-apple-notes/',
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
				question: 'Does Bear store plain Markdown files in a folder like Noura?',
				answer:
					'No. Bear stores notes locally inside a SQLite database and syncs them through Apple CloudKit. You can export notes to Markdown or TextBundle, or interact with them via BearCLI and Bear’s MCP server, whereas Noura stores every note, task, project, calendar item, and transcript as a live .md file directly in a folder you own.',
			},
			{
				question:
					'How does Bear Web work on Windows and Linux compared to Noura?',
				answer:
					'Bear Web (launched November 24, 2026) runs in a browser for Bear Pro subscribers ($3.99/mo or $39.99/yr), requires a primary Apple device syncing over iCloud, and does not work when Apple’s Advanced Data Protection is enabled. Noura ships native Rust desktop apps for Windows, Linux, and macOS that work offline with full E2EE sync.',
			},
			{
				question:
					'How do Bear 2.8’s MCP server and BearCLI compare to Noura Orbs?',
				answer:
					'Bear 2.8’s BearCLI, Claude Connector, and MCP server let external AI assistants read and edit Bear notes on demand. Noura also provides local noura mcp and direct plain-file editing, plus built-in AI chat and Orbs that run on schedules or workspace events with persistent Markdown memory, signed Grants, and Rule of Two outbound checks.',
			},
			{
				question: 'How does Bear Pro pricing in 2026 compare to Noura?',
				answer:
					'Bear Free ($0) covers one Apple device without sync or Bear Web; Bear Pro costs $3.99/mo or $39.99/yr starting November 24, 2026 (legacy subscribers keep $2.99/mo or $29.99/yr without Bear Web). Noura’s desktop app is free and MIT open source offline, hosted E2EE sync starts at Free ($0 for 100 MB, up to 4 members) and Standard ($4/mo yearly for 1 GB, up to 20 members), and self-hosting the MIT sync server costs $0.',
			},
			{
				question: 'Can I move my Bear notes into Noura?',
				answer:
					'Yes. Export your notes from Bear as Markdown (or TextBundle) into a folder on your computer, then open that folder directly in Noura on macOS, Windows, or Linux. Headings, links, lists, and Markdown formatting open directly without an import step.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-bear',
		title:
			'Noura vs Bear : dossier Markdown, code libre et Orbs au-delà de SQLite',
		metaTitle: 'Noura vs Bear : Markdown, E2EE et Orbs en Rust | Noura',
		description:
			'Comparez Noura et Bear (2.8–2.9 et Bear Web) : dossier Markdown contre SQLite/CloudKit, licence MIT, chiffrement, tarifs 2026, Tâches, Calendrier et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Bear a gagné un public fidèle grâce à sa typographie soignée sur Apple, ses étiquettes imbriquées et son éditeur Markdown rapide, enrichi en 2026 par BearCLI, un serveur MCP officiel, les Workspaces par étiquette, Mermaid et Bear Web. Noura suit une autre voie : des fichiers Markdown ordinaires dans un dossier à vous, des applications Rust libres sous licence MIT sur macOS, Windows et Linux, un chiffrement complet, Tâches, Projets, Calendrier, transcription hors ligne et agents Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-bear.webp',
			alt: 'Visuel comparatif Noura et Bear présentant les icônes des deux applications côte à côte',
			caption:
				'Bear mise sur des notes Markdown soignées sur Apple adossées à SQLite et CloudKit. Noura range notes, tâches, projets, calendrier, transcriptions et mémoire d’agents en fichiers Markdown dans un seul dossier.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'bear-strengths-in-2026-and-storage-limits',
				heading: 'Ce que Bear a lancé en 2026 et les limites de son architecture',
				paragraphs: [
					'Bear reste l’une des applications d’écriture les plus réussies sur macOS, iOS et iPadOS. Son éditeur Markdown Panda masque proprement la syntaxe tout en gardant les titres, tableaux, sections repliables, liens retour et #étiquettes/sous-étiquettes très réactifs même sur de grandes bibliothèques. Les croquis à l’Apple Pencil et l’export vers Markdown, TextBundle, HTML, DOCX ou PDF fonctionnent sans accroc.',
					'Shiny Frog a aussi livré des nouveautés majeures en 2026. Bear 2.8 a introduit BearCLI, un connecteur Claude et un serveur MCP officiel pour permettre aux développeurs et assistants externes d’interroger et d’éditer vos notes Bear. Bear 2.9 a ajouté les Workspaces par étiquette (pour transformer n’importe quelle étiquette en vue dédiée) ainsi que les diagrammes Mermaid. Le 24 novembre 2026, Bear Web a enfin ouvert l’accès par navigateur aux abonnés Bear Pro sur Windows, Linux et postes de travail.',
					'Les limites structurelles tiennent toujours au stockage et à l’ancrage Apple. Bear reste un logiciel fermé qui enregistre les notes dans une base SQLite locale synchronisée par Apple CloudKit plutôt que dans un dossier de fichiers .md ordinaires. Bear Web fonctionne uniquement dans un navigateur, exige un appareil Apple principal synchronisé sur iCloud et ne marche pas lorsque la Protection avancée des données (ADP) d’Apple est activée. Il n’existe toujours aucune application native sur Windows, Linux ou Android.',
				],
				figure: {
					src: '/blog/apps/bear.webp',
					alt: 'Interface macOS de Bear affichant la barre latérale d’étiquettes imbriquées, la liste de notes et une note Markdown avec tableau et image',
					caption:
						'Bear sur macOS avec sa barre latérale d’étiquettes imbriquées, sa liste de notes et son éditeur Markdown comprenant un tableau et une image.',
					width: 1920,
					height: 1403,
				},
			},
			{
				id: 'plain-markdown-folder-vs-sqlite-cloudkit',
				heading: 'Des fichiers Markdown sur disque face à SQLite et CloudKit',
				paragraphs: [
					'Même avec BearCLI et le serveur MCP de Bear, les outils externes passent toujours par l’interface de la base Bear ou par un export. Vous ne pouvez pas ouvrir votre bibliothèque Bear vivante dans VS Code ou Neovim, suivre l’historique dans Git ni lancer un script local sur un dossier .md sans export préalable.',
					'Noura renverse ce principe. Chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et conversation IA vit comme un fichier .md ordinaire dans un seul dossier sur votre disque. Les fichiers inchangés restent identiques octet pour octet à l’ouverture et à la fermeture, et des identifiants stables survivent aux déplacements et renommages dans Noura ou votre gestionnaire de fichiers.',
					'Noura conserve un index SQLite local pour la recherche plein texte instantanée, strictement en dehors de votre dossier comme simple cache jetable. Supprimez chaque fichier index.sqlite sur disque et Noura reconstruit exactement le même état à partir de vos fichiers Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque note, tâche, fiche de projet, entrée de calendrier et transcription dans Noura correspond à un fichier Markdown ordinaire sur disque.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'tasks-projects-calendar-transcription-and-plugins',
				heading:
					'Tâches, Projets, Calendrier, transcription hors ligne et extensions Wasm',
				paragraphs: [
					'Bear reste volontairement concentré sur les notes. Vous pouvez insérer des listes à cocher Markdown et regrouper des notes avec les Workspaces par étiquette, mais Bear n’intègre ni gestionnaire de tâches dédié, ni tableau de projets, ni calendrier, ni transcription hors ligne, ni système d’extensions tierces.',
					'Noura repose sur un noyau Rust natif léger (construit avec egui via eframe) qui gère les fichiers, la recherche, l’éditeur Markdown visuel et le moteur vocal local. Chaque module au-delà des notes tourne comme une extension WebAssembly optionnelle et remplaçable dans Wasmtime, sur la même frontière de permissions que les extensions tierces en Rust ou TypeScript. Activez chaque module dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Tâches offre les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Tout (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets organise vos chantiers en vues Tableau (Board), Liste (List) et Fichiers (Files) dans le même dossier Markdown.',
					'Calendrier affiche des grilles mois, semaine et jour avec vos tâches datées sans bricolage externe.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système hors ligne sur votre ordinateur et écrivent directement une transcription Markdown dans votre dossier, sans envoi vers un nuage.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Application de bureau Noura affichant la grille native de l’extension Calendrier reliée aux fichiers et tâches',
					caption:
						'Noura Calendrier fonctionne comme une extension WebAssembly intégrée avec vues mois, semaine et jour adossées à des fichiers Markdown.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-bear-mcp-and-cli',
				heading: 'Agents Orbs face à BearCLI et au serveur MCP de Bear',
				paragraphs: [
					'Bear 2.8 a nettement ouvert Bear aux flux IA avec BearCLI, le connecteur Claude et son serveur MCP officiel. Ces passerelles permettent à des clients externes comme Claude de lire, chercher et modifier vos notes Bear à la demande. Bear n’inclut toutefois ni chat IA intégré ni moteur pour exécuter des agents planifiés.',
					'En 2026, le travail avec l’IA s’est déplacé vers des agents durables qui conservent une mémoire et tournent selon un horaire ou un événement du dossier. Beaucoup doivent choisir entre maintenir un démon local bricolé comme OpenClaw sur leur poste ou confier fichiers et jetons à des machines virtuelles hébergées comme Claude Duet, Grok Bot, Meta Muse ou Manus. Lorsque Manus a dû effacer des mois de données utilisateurs en 2026 lors du dénouement de son rachat par Meta, on a vu le risque de laisser sa mémoire de travail dans la VM d’un fournisseur.',
					'Noura intègre des agents persistants directement dans votre dossier Markdown local grâce aux Orbs. Un Orb est un fichier Markdown contenant ses consignes, conserve sa mémoire à long terme en Markdown à côté de vos notes et s’exécute à la demande, selon un calendrier ou sur un événement (par exemple dès qu’une transcription de réunion se termine).',
					'Les garde-fous résident dans le noyau Rust au lieu de reposer sur un prompt. Des autorisations signées par appareil (Grants) bornent les dossiers, outils et hôtes réseau accessibles à chaque Orb. Dès qu’une exécution lit une entrée externe non fiable (web, édition partagée ou sortie d’outil), Noura applique la règle de deux (Rule of Two) et suspend tout appel sortant avant qu’un texte du dossier ne quitte l’appareil. Les Orbs fonctionnent avec vos clés API (BYOK), une connexion ChatGPT Plus/Pro ou des modèles locaux Ollama, en complément de noura mcp en local.',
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
				id: 'encryption-2026-pricing-and-platforms',
				heading: 'Limites du chiffrement, tarifs de novembre 2026 et plateformes',
				paragraphs: [
					'Bear synchronise via Apple CloudKit, prend en charge la Protection avancée des données (ADP) d’Apple pour le contenu CloudKit et propose le chiffrement par mot de passe sur des notes isolées. Deux nuances comptent au quotidien. D’abord, même avec ADP activé, Bear laisse volontairement les titres des notes et les noms d’étiquettes hors chiffrement ADP strict afin que CloudKit et l’application puissent les indexer et les requêter. Ensuite, Bear Web ne fonctionne pas avec les comptes où ADP est actif, ce qui force à choisir entre l’accès web sur Windows ou Linux et le niveau maximal de chiffrement iCloud.',
					'Noura chiffre tous les octets synchronisés sur votre appareil avant l’envoi par défaut afin que le serveur ne voie que des données chiffrées. L’application de bureau Rust et le serveur de synchronisation officiel sont libres sous licence MIT : vous pouvez auto-héberger la synchronisation chiffrée sur SQLite ou PostgreSQL gratuitement, sans compte Apple.',
					'Les tarifs de Bear ont évolué au lancement de Bear Web le 24 novembre 2026. Bear Gratuit (0 $) reste limité à un seul appareil Apple, sans synchronisation, sans chiffrement individuel et sans Bear Web. Les nouveaux abonnements Bear Pro coûtent 3,99 $/mois ou 39,99 $/an (avec synchro iCloud, Bear Web, thèmes, exports complets et chiffrement de note), tandis que les anciens abonnés d’avant le 24 novembre 2026 peuvent garder leur tarif historique de 2,99 $/mois ou 29,99 $/an sans Bear Web.',
					'L’application de bureau Rust de Noura est gratuite, libre sous licence MIT et illimitée hors ligne sans compte. La synchronisation chiffrée hébergée commence à Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres), puis Standard (4 $/mois en annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres), en plus de l’auto-hébergement MIT gratuit.',
					'Côté plateformes, Bear propose des applications natives soignées sur macOS, iOS et iPadOS ainsi que Bear Web dans un navigateur, sans application native Windows, Linux ou Android. Noura propose dès maintenant des applications Rust natives sur macOS, Windows et Linux, tandis que les versions iOS et Android suivent sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs Bear',
				paragraphs: [
					'Les deux applications privilégient la vitesse native et le confort d’écriture en Markdown. Elles divergent sur le stockage des fichiers, la licence libre, le périmètre du chiffrement, les plateformes et les modules intégrés.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Bear'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT libre (application de bureau et serveur de synchro)',
							'Code fermé (Shiny Frog)',
						],
						[
							'Format de stockage',
							'Fichiers Markdown (.md) dans un dossier ; cache SQLite externe jetable',
							'Base SQLite locale synchronisée via Apple CloudKit (exportable en Markdown/TextBundle)',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe en .md et diffs Git propres ; fichiers inchangés identiques octet pour octet',
							'Pas d’édition directe en dossier .md ; les flux externes passent par BearCLI, MCP ou export',
						],
						[
							'Chiffrement et synchro',
							'Synchro E2EE zéro-connaissance par défaut ou serveur MIT auto-hébergé (SQLite/PostgreSQL)',
							'Synchro CloudKit + verrouillage par note ; titres et étiquettes hors ADP strict ; Bear Web incompatible avec ADP',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité ; E2EE hébergée dès 0 $ (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus ; 0 $ auto-hébergé',
							'Gratuit 0 $ (1 appareil Apple, sans synchro) ; Bear Pro 3,99 $/mois ou 39,99 $/an avec Bear Web (anciens abonnés 2,99 $/mois ou 29,99 $/an sans Bear Web)',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm natives : Tâches (Aujourd’hui, 7 jours, Tout, Mes listes), Projets (Tableau, Liste, Fichiers), Calendrier',
							'Listes à cocher Markdown dans les notes et Workspaces par étiquette ; pas de vues Tâches, Projets ni Calendrier',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées vers Markdown',
							'Aucune fonction intégrée',
						],
						[
							'Extensibilité',
							'Extensions WebAssembly isolées (SDK Rust ou TypeScript) sur une même frontière',
							'Aucun système d’extensions (CLI, x-callback-url, Raccourcis et MCP uniquement)',
						],
						[
							'IA, CLI et MCP',
							'Chat IA, noura mcp local et Orbs (mémoire Markdown, horaires/événements, Grants, règle de deux ; BYOK, ChatGPT Plus/Pro, Ollama)',
							'BearCLI, connecteur Claude et serveur MCP officiel (Bear 2.8) ; pas de chat IA intégré ni d’agents autonomes',
						],
						[
							'Diagrammes et croquis',
							'Centré sur l’espace Markdown ; pas encore de croquis Apple Pencil ni de rendu Mermaid',
							'Diagrammes Mermaid (Bear 2.9), croquis Apple Pencil, sections repliables et thèmes',
						],
						[
							'Plateformes',
							'Applications Rust natives sur macOS, Windows et Linux (iOS et Android sur la feuille de route)',
							'macOS, iOS et iPadOS natifs + Bear Web (navigateur via iCloud) ; pas d’apps natives Windows, Linux ni Android',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon d’écrire',
				paragraphs: [
					'Gardez Bear si vous écrivez surtout sur Mac, iPhone et iPad, appréciez les Workspaces par étiquette, les diagrammes Mermaid et les croquis à l’Apple Pencil, et voulez des applications iOS et iPadOS éprouvées dès aujourd’hui.',
					'Choisissez Noura si vous voulez des fichiers Markdown vivants pour Git et vos éditeurs habituels, des applications de bureau Rust libres sur macOS, Windows et Linux, une synchronisation E2EE complète (hébergée dès 0 $ ou auto-hébergée sans titres ni étiquettes en clair), Tâches, Projets, Calendrier et transcription hors ligne intégrés, des extensions WebAssembly isolées et des agents Orbs.',
					'Pour tester Noura sur vos notes Bear, exportez une étiquette ou toute votre bibliothèque depuis Bear en Markdown (ou TextBundle) dans un dossier sur disque, ouvrez ce dossier directement dans Noura et activez vos modules dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'Bear 2.8–2.9 et Bear Web ont ajouté BearCLI, un serveur MCP, les Workspaces par étiquette, Mermaid et l’accès navigateur, mais Bear reste un logiciel fermé sur SQLite + CloudKit sans application native Windows, Linux ni Android.',
			'Même avec la Protection avancée des données d’Apple, Bear laisse les titres et étiquettes hors chiffrement ADP strict pour l’indexation et Bear Web ne prend pas ADP en charge ; Noura chiffre tous les octets côté client par défaut sous licence MIT.',
			'Noura associe un dossier Markdown vivant à des extensions WebAssembly optionnelles pour Tâches, Projets, Calendrier, transcription hors ligne et agents Orbs encadrés par Grants signés et règle de deux.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Apple Notes',
				href: '/fr/blog/noura-vs-apple-notes/',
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
					'Bear stocke-t-il des fichiers Markdown ordinaires dans un dossier comme Noura ?',
				answer:
					'Non. Bear enregistre les notes localement dans une base SQLite et les synchronise par Apple CloudKit. Vous pouvez exporter vers Markdown ou TextBundle, ou passer par BearCLI et le serveur MCP de Bear, tandis que Noura stocke chaque note, tâche, projet, événement de calendrier et transcription en fichier .md vivant dans un dossier à vous.',
			},
			{
				question:
					'Comment Bear Web sur Windows et Linux se compare-t-il à Noura ?',
				answer:
					'Bear Web (lancé le 24 novembre 2026) tourne dans un navigateur pour les abonnés Bear Pro (3,99 $/mois ou 39,99 $/an), exige un appareil Apple principal synchronisé sur iCloud et ne fonctionne pas si la Protection avancée des données (ADP) d’Apple est active. Noura propose des applications Rust natives sur Windows, Linux et macOS qui fonctionnent hors ligne avec synchro E2EE complète.',
			},
			{
				question:
					'Comment le serveur MCP et BearCLI de Bear 2.8 se comparent-ils aux Orbs de Noura ?',
				answer:
					'BearCLI, le connecteur Claude et le serveur MCP de Bear 2.8 permettent à des assistants externes de lire et modifier vos notes Bear à la demande. Noura offre aussi noura mcp en local et l’édition directe des fichiers .md, ainsi qu’un chat IA intégré et des Orbs planifiés ou déclenchés par événement avec mémoire Markdown persistante, Grants signés et règle de deux.',
			},
			{
				question: 'Comment les tarifs 2026 de Bear Pro se comparent-ils à Noura ?',
				answer:
					'Bear Gratuit (0 $) couvre un seul appareil Apple sans synchro ni Bear Web ; Bear Pro coûte 3,99 $/mois ou 39,99 $/an depuis le 24 novembre 2026 (les anciens abonnés conservent 2,99 $/mois ou 29,99 $/an sans Bear Web). L’application de bureau de Noura est gratuite et libre sous licence MIT hors ligne, la synchro E2EE hébergée démarre à 0 $ (100 Mo, jusqu’à 4 membres) puis 4 $/mois en annuel (Standard, 1 Go, jusqu’à 20 membres), et l’auto-hébergement MIT est gratuit.',
			},
			{
				question: 'Puis-je transférer mes notes Bear vers Noura ?',
				answer:
					'Oui. Exportez vos notes depuis Bear au format Markdown (ou TextBundle) dans un dossier sur votre ordinateur, puis ouvrez ce dossier directement dans Noura sur macOS, Windows ou Linux. Les titres, liens, listes et la mise en forme Markdown s’ouvrent directement sans étape d’importation.',
			},
		],
	},
};
