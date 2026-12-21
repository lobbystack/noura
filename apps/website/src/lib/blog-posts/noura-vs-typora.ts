import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-typora',
		title:
			'Noura vs. Typora: Native Rust, MIT Sync, and Orbs on the Same Plain Markdown Files',
		metaTitle: 'Noura vs. Typora: Plain Markdown, E2EE & Orbs | Noura',
		description:
			'Compare Noura and Typora 1.14 on plain Markdown folders, Rust vs. Electron, MIT open source vs. 3-device licenses, E2EE sync, Tasks, transcription, and Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '8 min read',
		author: 'Noura Team',
		lead: 'Typora and Noura share the same starting premise: your writing belongs in plain Markdown files on your own drive, rendered cleanly as you type. They split on what happens around the editor. Typora stays a closed-source Electron single-document editor priced at $14.99 for up to three devices, with no built-in sync. Noura is MIT open source in native Rust, adds zero-knowledge encrypted sync, and expands per folder with Tasks, Projects, Calendar, offline transcription, and Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-typora.webp',
			alt: 'Noura vs. Typora comparison graphic showing the Noura and Typora app icons side by side',
			caption:
				'Both apps edit plain local Markdown files directly on disk. Typora focuses on single-document live preview; Noura wraps the same folder in native Rust, E2EE sync, plugins, and Orbs.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'shared-markdown-kinship',
				heading:
					'What Typora gets right (and why Markdown writers stay loyal to it)',
				paragraphs: [
					'Of all the note apps on desktop, Typora has the closest file-format kinship with Noura. Open a folder of .md files in Typora and you edit those exact files directly on disk, without a proprietary database or an import wizard, using a live preview that hides raw Markdown punctuation until your cursor enters a block.',
					'Typora has also kept shipping practical releases through versions 1.10 to 1.14 without turning into a subscription service. A single $14.99 one-time payment buys a perpetual license on macOS, Windows, and Linux after a 15-day free trial. Version 1.13 upgraded to MathJax v4 for TeX math, moved to Mermaid 11.13 (adding Venn and Ishikawa diagrams), and introduced an official "Open in Typora" extension for VS Code and Cursor. Version 1.14 followed with a toggleable floating editor toolbar, custom sidebar filters, and keyboard tree navigation.',
					'Pair that with Typora’s CSS theme ecosystem and its Pandoc export bridge to Word, LaTeX, EPUB, and RTF, and it is easy to see why technical writers, academics, and developers have kept Typora in their dock for years.',
				],
				figure: {
					src: '/blog/apps/typora.webp',
					alt: 'Typora macOS window titled toc and headers.md showing a live-rendered table of contents, headings, blockquote, internal link, and footnote',
					caption:
						'Typora on macOS rendering a local Markdown file (toc and headers.md) with an inline table of contents, headings, blockquote, and footnote.',
					width: 1284,
					height: 1204,
				},
			},
			{
				id: 'rust-open-source-vs-electron-license',
				heading:
					'Native Rust under MIT vs. closed-source Electron and a 3-device cap',
				paragraphs: [
					'The friction with Typora shows up in its runtime and licensing rather than its file format. Under the hood, Typora is a closed-source Electron application packaged inside an app.asar bundle. Every window carries Chromium and Node.js overhead, and because the code is proprietary, you cannot audit how it handles your files or build extensions against a documented runtime.',
					'Typora also enforces a 15-day trial and a 3-device activation limit per $14.99 license. If you bounce between a work Mac, a Linux workstation, a Windows desktop, and a travel laptop, you end up deactivating and reactivating seats or buying a second license.',
					'Noura keeps the same direct-on-disk Markdown model while replacing Electron with a native Rust desktop app built on egui and eframe. Startup stays snappy and memory usage stays low across macOS, Windows, and Linux. Both the desktop app and the sync server are open source under the MIT license, free offline on as many machines as you own, without an account or a trial countdown. Unchanged Markdown files stay byte-for-byte identical through open, display, and close, and Noura’s local SQLite search index sits strictly outside your folder as a disposable cache that rebuilds cleanly from disk.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Noura opens ordinary Markdown folders directly in a native Rust interface, keeping your files plain on disk without Electron overhead or license seats.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'e2ee-sync-and-self-hosting',
				heading:
					'Built-in zero-knowledge E2EE sync vs. stitching together third-party cloud drives',
				paragraphs: [
					'Typora ships zero built-in sync and zero encryption. To keep notes moving between two computers, you place your folder inside iCloud Drive, Dropbox, Google Drive, Nextcloud, or Syncthing. That works fine for a solo writer until a cloud drive silently creates conflicted copies, strips file timestamps, or exposes plaintext Markdown to a provider that does not offer zero-knowledge encryption.',
					'Noura treats sync as optional and built in from the ground up with end-to-end encryption. Workspace bytes are encrypted on your device before they ever leave your computer, so the sync server only sees ciphertext. Because sync understands Noura’s file revisions and stable object IDs, moving or renaming files across machines stays clean.',
					'You can keep using Noura strictly offline with Git or Syncthing if you prefer. When you want managed encrypted sync, Noura includes a Free tier ($0, 100 MB, 1 workspace, up to 4 members), Standard ($4/mo billed yearly or $5 monthly, 1 GB, up to 20 members), and Plus ($8/mo yearly or $10 monthly, 10 GB, 10 workspaces, up to 20 members). If you would rather keep the server on your own hardware, deploy the official MIT sync server on SQLite or PostgreSQL at zero license cost.',
				],
			},
			{
				id: 'growing-beyond-a-single-document-editor',
				heading:
					'Growing past a single-document editor with sandboxed WebAssembly plugins',
				paragraphs: [
					'Typora is purposefully narrow: it edits one Markdown document at a time, plus a file tree sidebar. Once your notes turn into project plans, due dates, weekly schedules, or meeting recordings, you leave Typora for a separate task tracker, calendar app, and transcription tool.',
					'Noura starts just as quiet as a Markdown editor, then lets you switch on optional workflows folder by folder in Settings > Plugins. Files, search, the WYSIWYG Markdown editor, and the local speech kernel live in a small Rust core. Every feature beyond that ships as a replaceable WebAssembly plugin running in Wasmtime on the exact same capability boundary available to third-party Rust and TypeScript authors:',
				],
				bullets: [
					'Tasks adds Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links to workspace notes.',
					'Projects organizes multi-step work across Board, List, and Files views stored in the same Markdown folder.',
					'Calendar renders month, week, and day grids alongside dated tasks without syncing a separate tool.',
					'Dictation and Meeting Transcription capture microphone or system audio offline on your machine and write clean Markdown transcripts straight into your folder.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura native Tasks plugin showing Today, Next 7 days, All, and My lists views inside the Rust desktop app',
					caption:
						'Turn on Tasks, Projects, Calendar, or offline transcription per folder. Leave them off in folders where you only want plain Markdown writing.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-and-mcp-for-markdown-folders',
				heading:
					'Long-running Markdown agents (Orbs) and local MCP on your own folder',
				paragraphs: [
					'Typora connects to coding editors through its VS Code and Cursor extension, though it leaves AI chat, MCP integration, and background agent routines outside the app. To summarize a folder, pull follow-ups out of a call, or assemble a weekly review, you wire up separate scripts or external chat clients yourself.',
					'Noura builds AI directly into the same Markdown folder through chat, local noura mcp, and Orbs. An Orb is a long-running agent defined in a plain Markdown file. It stores its persistent memory as Markdown right beside your notes and runs on demand, on a schedule, or when a workspace event fires (such as a new meeting transcript finishing on disk).',
					'Security rules live in the Rust runtime instead of hoping a prompt refuses bad instructions. Each Orb runs under signed per-device Grants that restrict which folders, tools, and network hosts it can touch. Whenever an Orb reads untrusted input from the web, a shared edit, or a tool response, Noura applies the Rule of Two and pauses outbound network calls before local text can leave your computer. You can run Orbs with BYOK API keys, ChatGPT Plus/Pro sign-in, or local Ollama models, while external tools like Claude Code or Cursor connect over local noura mcp or edit the Markdown files directly.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura Orbs keep persistent memory in plain Markdown and run scheduled or event-triggered tasks under signed Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. Typora',
				paragraphs: [
					'Both tools respect plain Markdown files on disk. The difference comes down to open-source native Rust vs. closed-source Electron, built-in encrypted sync, and whether you want a focused editor or a modular workspace.',
				],
				table: {
					headers: ['Capability', 'Noura', 'Typora (1.13–1.14)'],
					rows: [
						[
							'License & source',
							'MIT open source (desktop app and sync server)',
							'Closed source, proprietary commercial app',
						],
						[
							'Runtime & architecture',
							'Native Rust + egui desktop binary (low RAM, fast startup)',
							'Electron (Chromium + Node.js packaged in app.asar)',
						],
						[
							'Storage format',
							'Plain Markdown (.md) files in one folder; disposable external SQLite cache',
							'Plain Markdown (.md) files directly on disk',
						],
						[
							'Pricing & device limits',
							'Free & unlimited offline on unlimited devices; optional hosted E2EE from $0 Free (100 MB) to $4/mo yr Standard / $8/mo yr Plus; $0 self-host',
							'15-day free trial; $14.99 one-time license valid on up to 3 devices',
						],
						[
							'Sync & encryption',
							'Built-in zero-knowledge E2EE hosted sync or MIT self-hosted server (SQLite/PostgreSQL)',
							'None built in (relies on iCloud, Dropbox, Git, or Syncthing)',
						],
						[
							'Typesetting & export',
							'WYSIWYG Markdown editor with byte-for-byte preservation on unchanged files',
							'MathJax v4, Mermaid 11.13, custom CSS themes, native PDF/HTML + Pandoc export (DOCX, LaTeX, EPUB)',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in optional Wasm plugins: Tasks, Projects (Board/List/Files), Calendar',
							'None built in (single-document Markdown editor)',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription straight to Markdown',
							'None built in',
						],
						[
							'Plugin system',
							'Sandboxed WebAssembly plugins (Rust or TypeScript SDK) toggled per folder',
							'No official plugin runtime (CSS themes + VS Code/Cursor "Open in Typora" extension)',
						],
						[
							'AI & long-running agents',
							'Built-in AI chat, local noura mcp, and Orbs (Markdown memory, schedules/events, Grants, Rule of Two; BYOK, ChatGPT Plus/Pro, Ollama)',
							'None built in',
						],
						[
							'Platforms',
							'Native macOS, Windows, and Linux (iOS & Android on roadmap)',
							'macOS, Windows, and Linux (no official mobile apps)',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which one fits how you write and work',
				paragraphs: [
					'Stay with Typora if you want a dedicated single-document Markdown writer with MathJax v4, Mermaid 11.13 diagrams, custom CSS themes, and one-click Pandoc export to Word, LaTeX, or EPUB, and you are happy syncing files through Git, iCloud, or Syncthing on three or fewer machines.',
					'Choose Noura if you want the same plain Markdown folder ownership in a free, MIT-licensed native Rust app with no 3-device cap, built-in zero-knowledge E2EE sync or $0 self-hosting, and optional workspace tools (Tasks, Projects, Calendar, offline Dictation and Meeting Transcription, plus Orbs agents and local MCP) that stay out of your way until you turn them on.',
					'Because both apps edit ordinary .md files, trying Noura takes zero migration: open a copy of your existing Typora folder in Noura on macOS, Windows, or Linux, leave every plugin off for pure Markdown writing, or toggle on Tasks, Calendar, and AI in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'Typora and Noura both edit plain local .md files directly on disk, so you can open the same folder in either app with no export step.',
			'Typora is a closed-source Electron app with a 15-day trial, a $14.99 license capped at 3 devices, and no built-in sync; Noura is MIT open source in native Rust, free offline on unlimited devices, with built-in E2EE sync and $0 self-hosting.',
			'Typora shines at MathJax v4, Mermaid 11.13, CSS themes, and Pandoc publishing, while Noura adds optional sandboxed Tasks, Projects, Calendar, offline transcription, local MCP, and long-running Orbs agents.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Obsidian',
				href: '/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Craft',
				href: '/blog/noura-vs-craft/',
			},
			{
				label: 'Self-host encrypted Markdown sync',
				href: '/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Best Obsidian alternatives',
				href: '/blog/best-obsidian-alternatives/',
			},
		],
		faqs: [
			{
				question: 'Can I open my Typora Markdown folder directly in Noura?',
				answer:
					'Yes. Both Typora and Noura work on plain .md files on your drive. Point Noura at your folder (or a backup copy if you want to test side by side) and your notes open immediately. Unchanged files remain byte-for-byte identical when opened and closed.',
			},
			{
				question: 'How does Typora’s $14.99 license compare to Noura’s pricing?',
				answer:
					'Typora offers a 15-day free trial followed by a $14.99 one-time license valid on up to 3 devices, with no built-in sync. Noura’s native Rust desktop app is free and MIT open source offline on unlimited devices. Optional end-to-end encrypted sync starts at $0 Free (100 MB), $4/mo yearly Standard (1 GB), and $8/mo yearly Plus (10 GB), or $0 if you self-host the MIT sync server.',
			},
			{
				question: 'Is Typora open source like Noura?',
				answer:
					'No. Typora is closed-source commercial software built on Electron (packaged in app.asar). Both Noura’s Rust desktop application and its end-to-end encrypted sync server are open source under the MIT license.',
			},
			{
				question: 'Does Typora have built-in sync or end-to-end encryption?',
				answer:
					'No. Typora leaves syncing and encryption to third-party tools like iCloud Drive, Dropbox, Git, or Syncthing. Noura includes built-in zero-knowledge end-to-end encrypted sync on both its hosted plans and its self-hosted MIT server.',
			},
			{
				question:
					'Can I use Noura strictly as a minimal Markdown editor like Typora?',
				answer:
					'Yes. Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI are optional WebAssembly plugins toggled per folder in Settings > Plugins. Switch them off in a writing folder and Noura stays focused purely on your local Markdown files.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-typora',
		title:
			'Noura vs Typora : Rust natif, synchro MIT et Orbs sur les mêmes fichiers Markdown',
		metaTitle: 'Noura vs Typora : Markdown local, E2EE et Orbs | Noura',
		description:
			'Comparez Noura et Typora 1.14 : fichiers Markdown locaux, Rust face à Electron, licence MIT contre limite de 3 appareils, synchro E2EE, Tâches et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '8 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Typora et Noura partent du même principe : vos textes vivent dans de vrais fichiers Markdown sur votre disque, mis en forme à mesure que vous écrivez. Ils se séparent sur tout ce qui entoure l’éditeur. Typora reste un éditeur Electron à code fermé vendu 14,99 $ pour trois appareils au maximum, sans synchronisation intégrée. Noura est libre sous licence MIT en Rust natif, inclut la synchronisation chiffrée de bout en bout et ajoute par dossier Tâches, Projets, Calendrier, transcription hors ligne et agents Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-typora.webp',
			alt: 'Visuel comparatif Noura et Typora présentant les icônes des deux applications côte à côte',
			caption:
				'Les deux applications éditent de vrais fichiers Markdown sur disque. Typora se concentre sur l’aperçu en direct d’un document ; Noura ajoute Rust natif, synchro E2EE, extensions et Orbs sur le même dossier.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'shared-markdown-kinship',
				heading:
					'Ce que Typora réussit bien (et pourquoi tant d’auteurs Markdown lui restent fidèles)',
				paragraphs: [
					'Parmi tous les éditeurs de bureau, Typora est celui dont le format de fichiers ressemble le plus à Noura. Ouvrez un dossier de fichiers .md dans Typora et vous éditez directement ces fichiers sur disque, sans base propriétaire ni assistant d’importation, avec un aperçu en direct qui masque la syntaxe Markdown tant que le curseur reste hors du bloc.',
					'Typora a continué d’évoluer de la version 1.10 à la 1.14 sans passer à l’abonnement. Un paiement unique de 14,99 $ donne une licence perpétuelle sur macOS, Windows et Linux après un essai gratuit de 15 jours. La version 1.13 a adopté MathJax v4 pour les formules TeX, mis à jour Mermaid en 11.13 (avec les diagrammes de Venn et d’Ishikawa) et publié une extension officielle « Open in Typora » pour VS Code et Cursor. La version 1.14 a ajouté une barre d’outils flottante activable, des filtres personnalisés dans l’arborescence et une meilleure navigation au clavier.',
					'Ajoutez à cela ses thèmes CSS et son export via Pandoc vers Word, LaTeX, EPUB et RTF : on comprend vite pourquoi de nombreux rédacteurs techniques, chercheurs et développeurs gardent Typora installé depuis des années.',
				],
				figure: {
					src: '/blog/apps/typora.webp',
					alt: 'Fenêtre macOS de Typora intitulée toc and headers.md affichant une table des matières rendue en direct, des titres, une citation, un lien interne et une note de bas de page',
					caption:
						'Typora sur macOS affichant un fichier Markdown local (toc and headers.md) avec table des matières en ligne, titres, citation et note de bas de page.',
					width: 1284,
					height: 1204,
				},
			},
			{
				id: 'rust-open-source-vs-electron-license',
				heading:
					'Rust natif sous licence MIT face à Electron fermé et à la limite de 3 appareils',
				paragraphs: [
					'Les limites de Typora tiennent moins à ses fichiers qu’à son moteur et à sa licence. Sous le capot, Typora est une application Electron à code fermé empaquetée dans une archive app.asar. Chaque fenêtre embarque le poids de Chromium et Node.js, et comme le code reste propriétaire, il est impossible d’auditer son fonctionnement ni de créer des extensions sur une interface documentée.',
					'Typora impose aussi un essai de 15 jours et une limite d’activation à 3 appareils par licence à 14,99 $. Si vous alternez entre un Mac de bureau, une station Linux, un PC Windows et un portable de voyage, vous devez désactiver un poste ou acheter une seconde licence.',
					'Noura reprend le même principe de fichiers Markdown directs sur disque, mais remplace Electron par une application native en Rust construite avec egui et eframe. Le démarrage reste vif et la consommation mémoire contenue sur macOS, Windows et Linux. L’application de bureau comme le serveur de synchronisation sont libres sous licence MIT et gratuits hors ligne sur tous vos postes, sans compte obligatoire ni période d’essai. Les fichiers inchangés restent identiques octet pour octet à l’ouverture et à la fermeture, et l’index SQLite de recherche vit strictement hors du dossier comme cache jetable reconstruit automatiquement depuis le disque.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Noura ouvre directement vos dossiers Markdown dans une interface Rust native, sans surcharge Electron ni activation limitée par poste.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'e2ee-sync-and-self-hosting',
				heading:
					'Synchronisation E2EE intégrée contre bricolage sur disques cloud tiers',
				paragraphs: [
					'Typora n’inclut aucune synchronisation et aucun chiffrement. Pour retrouver vos notes sur deux machines, vous devez placer votre dossier dans iCloud Drive, Dropbox, Google Drive, Nextcloud ou Syncthing. Cette approche suffit souvent en solo, jusqu’au jour où un disque cloud crée des copies en conflit, altère les dates de modification ou stocke vos fichiers Markdown en clair sur un serveur qui peut les lire.',
					'Dans Noura, la synchronisation reste optionnelle et chiffrée de bout en bout dès l’origine. Chaque octet est chiffré sur votre appareil avant de quitter votre ordinateur, si bien que le serveur ne voit que des données chiffrées. Comme la synchronisation connaît les révisions de fichiers et les identifiants stables de Noura, déplacer ou renommer des notes entre plusieurs postes reste fiable.',
					'Vous pouvez continuer d’utiliser Noura entièrement hors ligne avec Git ou Syncthing. Si vous souhaitez une synchronisation chiffrée hébergée, Noura offre un forfait Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois en annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres). Pour tout garder chez vous, le serveur officiel sous licence MIT s’auto-héberge gratuitement sur SQLite ou PostgreSQL.',
				],
			},
			{
				id: 'growing-beyond-a-single-document-editor',
				heading:
					'Dépasser l’éditeur de document unique grâce aux extensions WebAssembly isolées',
				paragraphs: [
					'Typora reste volontairement centré sur un fichier Markdown à la fois et une barre latérale de fichiers. Dès que vos notes débouchent sur des tâches datées, un suivi de projet, un agenda ou un enregistrement de réunion, il faut quitter Typora pour trois autres applications.',
					'Noura démarre avec la même sobriété sur vos notes Markdown, puis vous laisse activer des modules optionnels dossier par dossier dans Réglages > Extensions. Les fichiers, la recherche, l’éditeur Markdown visuel et le moteur vocal local forment un noyau Rust compact. Tout le reste tourne comme extension WebAssembly remplaçable dans Wasmtime, sur la même frontière de permissions que les extensions tierces écrites en Rust ou TypeScript :',
				],
				bullets: [
					'Tâches ajoute les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Tout (All) et Mes listes (My lists) avec échéances, priorités et liens vers vos notes.',
					'Projets organise le travail de fond en vues Tableau (Board), Liste (List) et Fichiers (Files) dans le même dossier Markdown.',
					'Calendrier affiche vos grilles mois, semaine et jour avec vos tâches datées sans synchroniser un outil externe.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système hors ligne sur votre poste et écrivent une transcription Markdown propre directement dans votre dossier.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Extension native Tâches de Noura affichant les vues Aujourd’hui, 7 prochains jours, Tout et Mes listes dans l’application Rust',
					caption:
						'Activez Tâches, Projets, Calendrier ou la transcription hors ligne dossier par dossier, ou laissez-les éteints dans un dossier consacré à l’écriture.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-and-mcp-for-markdown-folders',
				heading:
					'Des agents Markdown persistants (Orbs) et un serveur MCP local sur votre dossier',
				paragraphs: [
					'Typora communique bien avec VS Code et Cursor via son extension dédiée, mais laisse le chat IA, le protocole MCP et l’automatisation par agents en dehors de l’application. Pour résumer un dossier, extraire des actions d’un compte rendu ou préparer une revue hebdomadaire, il faut monter ses propres scripts ou clients externes.',
					'Noura intègre l’IA directement dans votre dossier Markdown avec le chat, noura mcp en local et les Orbs. Un Orb est un agent persistant défini dans un fichier Markdown ordinaire. Il enregistre sa mémoire à long terme en Markdown à côté de vos notes et s’exécute à la demande, selon un horaire ou sur un événement du dossier (par exemple à la fin d’une transcription de réunion).',
					'Le contrôle des accès repose sur le moteur Rust plutôt que sur la discipline d’un prompt. Chaque Orb fonctionne sous des autorisations signées par appareil (Grants) qui limitent ses dossiers, ses outils et ses hôtes réseau. Dès qu’une exécution lit une source externe non fiable (page web, édition partagée ou retour d’outil), Noura applique la règle de deux (Rule of Two) et suspend les appels sortants avant qu’un texte local ne puisse sortir de votre ordinateur. Les Orbs acceptent vos clés API (BYOK), une connexion ChatGPT Plus/Pro ou Ollama en local, et des outils externes comme Claude Code ou Cursor accèdent au dossier via noura mcp ou directement sur disque.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface IA et Orbs de Noura travaillant directement sur les fichiers Markdown locaux sous contrôle de permissions explicites',
					caption:
						'Les Orbs de Noura gardent leur mémoire en Markdown ordinaire et exécutent des tâches planifiées ou déclenchées sous Grants signés et règle de deux.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs Typora',
				paragraphs: [
					'Les deux outils respectent vos fichiers Markdown sur disque. L’écart porte sur le moteur Rust libre face à Electron fermé, la synchronisation chiffrée intégrée et le passage d’un simple éditeur à un espace modulaire.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Typora (1.13–1.14)'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT libre (application de bureau et serveur de synchro)',
							'Code fermé, logiciel commercial propriétaire',
						],
						[
							'Moteur et architecture',
							'Binaire natif Rust + egui (mémoire légère, démarrage rapide)',
							'Electron (Chromium + Node.js empaquetés dans app.asar)',
						],
						[
							'Format de stockage',
							'Fichiers Markdown (.md) dans un dossier ; cache SQLite externe jetable',
							'Fichiers Markdown (.md) directement sur disque',
						],
						[
							'Tarifs et appareils',
							'Gratuit illimité hors ligne sur un nombre illimité d’appareils ; E2EE hébergée dès 0 $ (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus ; 0 $ auto-hébergé',
							'Essai gratuit de 15 jours ; licence unique à 14,99 $ valable sur 3 appareils max',
						],
						[
							'Synchro et chiffrement',
							'Synchro E2EE zéro-connaissance hébergée ou serveur MIT auto-hébergé (SQLite/PostgreSQL)',
							'Aucune intégrée (passe par iCloud, Dropbox, Git ou Syncthing)',
						],
						[
							'Mise en page et export',
							'Éditeur Markdown visuel préservant les fichiers inchangés octet pour octet',
							'MathJax v4, Mermaid 11.13, thèmes CSS personnalisés, export PDF/HTML + Pandoc (DOCX, LaTeX, EPUB)',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm optionnelles intégrées : Tâches, Projets (Tableau/Liste/Fichiers), Calendrier',
							'Aucune fonction intégrée (éditeur d’un document à la fois)',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées vers Markdown',
							'Aucune fonction intégrée',
						],
						[
							'Système d’extensions',
							'Extensions WebAssembly isolées (SDK Rust ou TypeScript) activables par dossier',
							'Aucun moteur d’extensions officiel (thèmes CSS + extension VS Code/Cursor « Open in Typora »)',
						],
						[
							'IA et agents durables',
							'Chat IA intégré, noura mcp local et Orbs (mémoire Markdown, horaires/événements, Grants, règle de deux ; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Aucune fonction intégrée',
						],
						[
							'Plateformes',
							'macOS, Windows et Linux natifs (iOS et Android sur la feuille de route)',
							'macOS, Windows et Linux (pas d’applications mobiles officielles)',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon d’écrire et de travailler',
				paragraphs: [
					'Restez sur Typora si vous voulez un éditeur Markdown consacré à la rédaction documentaire avec MathJax v4, les diagrammes Mermaid 11.13, les thèmes CSS personnalisés et l’export Pandoc vers Word, LaTeX ou EPUB, et que synchroniser vos fichiers par Git, iCloud ou Syncthing sur trois postes au plus vous convient.',
					'Choisissez Noura si vous voulez la même maîtrise de vos dossiers Markdown dans une application native en Rust libre sous licence MIT sans plafond de 3 appareils, avec synchronisation E2EE intégrée ou auto-hébergement gratuit, et des modules optionnels (Tâches, Projets, Calendrier, Dictée et Transcription hors ligne, agents Orbs et MCP local) qui restent discrets tant que vous ne les activez pas.',
					'Comme les deux logiciels ouvrent des fichiers .md ordinaires, l’essai ne demande aucune migration : ouvrez une copie de votre dossier Typora dans Noura sur macOS, Windows ou Linux, laissez les extensions éteintes pour écrire simplement ou activez Tâches, Calendrier et IA dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'Typora et Noura éditent tous deux de vrais fichiers .md sur disque : vous pouvez ouvrir le même dossier dans l’un ou l’autre sans aucune étape d’export.',
			'Typora est un logiciel Electron fermé avec essai de 15 jours, licence à 14,99 $ limitée à 3 appareils et sans synchronisation ; Noura est libre sous licence MIT en Rust natif, gratuit hors ligne sans plafond d’appareils, avec synchro E2EE et auto-hébergement gratuit.',
			'Typora excelle sur MathJax v4, Mermaid 11.13, les thèmes CSS et Pandoc, tandis que Noura ajoute en option Tâches, Projets, Calendrier, transcription hors ligne, MCP local et agents Orbs.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Obsidian',
				href: '/fr/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs Craft',
				href: '/fr/blog/noura-vs-craft/',
			},
			{
				label: 'Auto-héberger une synchro Markdown chiffrée',
				href: '/fr/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Meilleures alternatives à Obsidian',
				href: '/fr/blog/best-obsidian-alternatives/',
			},
		],
		faqs: [
			{
				question: 'Puis-je ouvrir mon dossier Markdown Typora directement dans Noura ?',
				answer:
					'Oui. Typora et Noura lisent et écrivent tous deux des fichiers .md ordinaires sur votre disque. Ouvrez votre dossier (ou une copie de test) dans Noura et vos notes apparaissent tout de suite. Les fichiers inchangés restent identiques octet pour octet à l’ouverture et à la fermeture.',
			},
			{
				question: 'Comment la licence à 14,99 $ de Typora se compare-t-elle aux tarifs de Noura ?',
				answer:
					'Typora propose un essai gratuit de 15 jours suivi d’une licence unique à 14,99 $ limitée à 3 appareils, sans synchronisation incluse. L’application de bureau Rust de Noura est gratuite et libre sous licence MIT hors ligne sur un nombre illimité d’appareils. La synchronisation chiffrée de bout en bout optionnelle débute à 0 $ Gratuit (100 Mo), 4 $/mois en annuel Standard (1 Go) et 8 $/mois en annuel Plus (10 Go), ou 0 $ en auto-hébergeant le serveur MIT.',
			},
			{
				question: 'Typora est-il open source comme Noura ?',
				answer:
					'Non. Typora est un logiciel commercial à code fermé construit sur Electron (empaqueté dans app.asar). L’application de bureau Rust de Noura et son serveur de synchronisation E2EE sont tous deux open source sous licence MIT.',
			},
			{
				question: 'Typora inclut-il la synchronisation ou le chiffrement de bout en bout ?',
				answer:
					'Non. Typora s’en remet à des outils tiers comme iCloud Drive, Dropbox, Git ou Syncthing. Noura intègre une synchronisation chiffrée de bout en bout zéro-connaissance sur ses forfaits hébergés comme sur son serveur MIT auto-hébergé.',
			},
			{
				question:
					'Puis-je utiliser Noura uniquement comme éditeur Markdown minimaliste, à la façon de Typora ?',
				answer:
					'Oui. Tâches, Projets, Calendrier, Dictée, Transcription de réunions et IA sont des extensions WebAssembly optionnelles activables dossier par dossier dans Réglages > Extensions. Désactivez-les dans un dossier d’écriture pour garder une interface centrée uniquement sur vos fichiers Markdown.',
			},
		],
	},
};
