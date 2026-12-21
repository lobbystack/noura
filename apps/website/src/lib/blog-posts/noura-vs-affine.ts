import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-affine',
		title:
			'Noura vs. AFFiNE: Plain Markdown, Unsplit MIT Sync, and Orbs Beyond Binary CRDTs',
		metaTitle: 'Noura vs. AFFiNE: Markdown, MIT Sync & Orbs | Noura',
		description:
			'Compare Noura and AFFiNE on plain Markdown vs. .affine SQLite files, MIT vs. EE 10-seat self-hosting, E2EE sync, 2026 pricing, offline transcription, and Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'AFFiNE blends Notion-style pages, tables, and Miro-style infinite whiteboards into one local-first app with a 10 GB free cloud tier and native MCP support. Noura takes a simpler and more open route: ordinary Markdown files in one folder on disk, a native Rust desktop app and sync server both under the MIT license with no seat caps, zero-knowledge end-to-end encryption, offline transcription, and persistent Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-affine.webp',
			alt: 'Noura vs. AFFiNE comparison graphic showing the Noura and AFFiNE app icons side by side',
			caption:
				'AFFiNE combines block documents and infinite whiteboards inside SQLite CRDT workspaces. Noura keeps notes, tasks, projects, calendar entries, transcripts, and agent memory as plain Markdown files in one folder.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'affine-strengths-and-file-format',
				heading: 'AFFiNE’s hybrid whiteboard canvas vs. how your files live on disk',
				paragraphs: [
					'AFFiNE earns its following by unifying block documents, structured tables, and an infinite Miro-style Edgeless whiteboard inside a single editor built on BlockSuite. Switching a page into a visual canvas takes one click, local workspaces are free and unlimited, and the hosted Free plan includes 10 GB of cloud storage for up to 3 members across 3 devices.',
					'AFFiNE has also invested in developer and self-hosting ergonomics. You can deploy the backend with Docker Compose (using PostgreSQL with pgvector, Redis, and S3 or Cloudflare R2 object storage), connect self-hosted BYOK language models, and wire external tools to workspaces through AFFiNE’s native MCP server (affine-mcp-server).',
					'The catch shows up when you inspect the files on your drive. AFFiNE stores local workspaces inside SQLite databases holding Yjs binary CRDT updates and packages full backups into .affine files. Those files cannot be opened or edited directly in VS Code, Neovim, or Git. Individual pages export to Markdown from the desktop and web apps, while full-workspace Markdown exports remain limited without community scripts, and Edgeless whiteboard layouts flatten on export.',
				],
				figure: {
					src: '/blog/apps/affine.webp',
					alt: 'AFFiNE desktop workspace in a dark community theme showing the sidebar, Getting Started document, and a blocks table',
					caption:
						'AFFiNE desktop workspace in a dark community theme with its sidebar, Getting Started document, and data-intensive blocks table.',
					width: 1440,
					height: 1000,
				},
			},
			{
				id: 'plain-markdown-and-native-rust',
				heading: 'Plain Markdown files in one folder and a lighter Rust desktop',
				paragraphs: [
					'Noura stores every note, task, project brief, calendar entry, meeting transcript, and AI conversation as a normal .md file in one folder you choose on your computer. You can diff the folder in Git, search it with ripgrep, edit a note in Neovim or VS Code, or copy it to an external drive without an export step.',
					'Unchanged notes stay byte-for-byte identical when opened and closed, and stable object IDs survive moves and renames inside Noura or your file manager. Noura still uses SQLite for instant full-text search, strictly outside your workspace folder as a disposable cache. Delete every index.sqlite file on disk and Noura rebuilds the exact same workspace state from your Markdown files.',
					'Desktop weight also differs noticeably. AFFiNE runs an Electron desktop wrapper around a web canvas engine, which pushes memory use upward once you keep large documents and whiteboards open. Noura is written natively in Rust with egui (via eframe) for macOS, Windows, and Linux, keeping startup snappy and RAM usage low.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every note, task, project brief, calendar record, and transcript in Noura maps directly to an ordinary Markdown file on your drive.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'split-licensing-self-hosting-and-e2ee',
				heading: 'Unsplit MIT licensing, simpler self-hosting, and zero-knowledge E2EE',
				paragraphs: [
					'Many teams assume AFFiNE is fully MIT open source because its frontend and BlockSuite editor carry the MIT license. In practice, AFFiNE uses a split license: the backend server under packages/backend/server is source-available under the AFFiNE EE License. Free self-hosting is capped at 10 seats per workspace, and commercial use or scaling beyond that limit requires a paid agreement with AFFiNE.',
					'Running AFFiNE’s self-hosted stack also means operating PostgreSQL with the pgvector extension, Redis, and S3-compatible storage alongside the server containers. On AFFiNE’s cloud side, synced workspaces are encrypted in transit and on the server, without zero-knowledge end-to-end encryption.',
					'Noura keeps both sides of the stack under the MIT license: the native Rust desktop app and the official sync server binary. Self-hosting has zero seat caps and zero license fees. On a small VPS or homelab machine, Noura’s sync server runs on a single embedded SQLite database with no Redis or vector database to maintain, and scales to PostgreSQL and S3-compatible object storage when you need multiple nodes. Every synced workspace is end-to-end encrypted on your device before upload, so neither our hosted servers nor a self-hosted VPS can read your notes or attachments.',
				],
			},
			{
				id: 'plugins-tasks-and-offline-transcription',
				heading:
					'Sandboxed WebAssembly plugins, built-in Tasks, and offline transcription',
				paragraphs: [
					'AFFiNE handles inline checklists, journals, and table views inside documents, while offering no built-in offline voice dictation or meeting transcription. Extending the app means working inside BlockSuite’s web stack rather than toggling isolated desktop modules.',
					'Noura keeps its Rust core small: local file safety, full-text search, the WYSIWYG Markdown editor, and the local speech kernel. Every workflow beyond notes ships as an optional, replaceable WebAssembly plugin running in Wasmtime on the same capability boundary used by third-party Rust and TypeScript plugins. Enable only what each folder needs in Settings > Plugins:',
				],
				bullets: [
					'Tasks adds Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links to workspace notes.',
					'Projects organizes multi-step work across Board, List, and Files views backed by the same Markdown folder.',
					'Calendar renders month, week, and day grids alongside dated tasks without third-party calendar glue.',
					'Dictation and Meeting Transcription capture microphone or system audio locally offline and write clean Markdown transcripts directly into your folder with zero cloud upload.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura native Tasks plugin showing Today, Next 7 days, All, and My lists views inside the Rust desktop app',
					caption:
						'Noura Tasks ships as a first-party WebAssembly plugin with native desktop views backed by plain Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-affine-ai-and-mcp',
				heading: 'Long-running Orbs agents vs. AFFiNE AI and affine-mcp-server',
				paragraphs: [
					'AFFiNE gives developers a strong starting point for AI integrations: affine-mcp-server lets external clients query workspace documents, and self-hosted setups support BYOK models. On AFFiNE Cloud, built-in AI features sit behind the AFFiNE AI add-on at around $8.90/mo billed yearly, and interactions remain request-driven while you are actively prompting.',
					'Everyday agent work in 2026 has moved past one-off chat prompts toward persistent, long-running agents that keep memory and run on schedules or workspace events. Today most people get stuck choosing between babysitting a DIY local daemon like OpenClaw or handing working files and tokens to hosted cloud VMs like Claude Duet, Grok Bot, Meta Muse, and Manus. When Manus had to wipe months of user data during its 2026 Meta acquisition unwind, it showed the risk of leaving agent memory and working files on a vendor’s virtual machine.',
					'Noura builds persistent agents straight into your Markdown folder through Orbs. An Orb is a plain Markdown file containing instructions, saves its long-term memory as Markdown beside your notes, and runs on demand, on a schedule, or when a workspace event fires (for instance, right after an offline meeting transcript finishes).',
					'Safety rules are enforced by Noura’s Rust runtime rather than hoping a prompt refuses a bad request. Signed per-device Grants bound which folders, tools, and network hosts each Orb can access. Whenever a run reads untrusted input from the web, a shared edit, or a tool response, Noura applies the Rule of Two and pauses outbound network calls before workspace text can leave your machine. Orbs run with BYOK API keys, ChatGPT Plus/Pro sign-in, or local Ollama models at no Noura add-on fee, and external coding agents connect through local noura mcp or edit the Markdown folder directly.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura Orbs execute scheduled and event-driven routines directly on your Markdown folder, storing persistent memory in plain files under signed Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'pricing-and-platforms-2026',
				heading: '2026 pricing and platform coverage',
				paragraphs: [
					'AFFiNE’s hosted Free plan is generous on storage: 10 GB, up to 3 members, and 3 devices at $0. Moving up costs roughly $6.75/mo billed yearly ($7.99/mo monthly) for Pro with 100 GB, roughly $10–$12/seat/mo for Team, or $499.99 once for the Believer lifetime tier. Adding hosted AFFiNE AI costs roughly $8.90/mo billed yearly on top, and self-hosting stays free up to 10 seats per workspace under the EE license.',
					'Noura’s MIT desktop app is free and unlimited offline with no account, no block cap, and no separate AI add-on fee. If you want hosted end-to-end encrypted sync, Noura offers Free ($0, 100 MB, 1 workspace, up to 4 members), Standard ($4/mo billed yearly or $5/mo monthly, 1 GB, up to 20 members), and Plus ($8/mo yearly or $10/mo monthly, 10 GB, 10 workspaces, up to 20 members). Self-hosting the official MIT sync server costs $0 in license fees regardless of team size.',
					'Platform availability is the clearest trade-off right now. AFFiNE ships across macOS, Windows, Linux, Web, iOS, and Android today. Noura runs natively on macOS, Windows, and Linux right now, while iOS and Android apps are still on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. AFFiNE',
				paragraphs: [
					'Both workspaces value local-first desktop work and MCP interoperability. They split on plain-file storage, backend licensing, end-to-end encryption, whiteboards, and persistent agents.',
				],
				table: {
					headers: ['Capability', 'Noura', 'AFFiNE'],
					rows: [
						[
							'License & source',
							'Unsplit MIT open source (desktop app and sync server)',
							'Split: MIT frontend/BlockSuite; source-available AFFiNE EE License backend',
						],
						[
							'Self-hosting & seat caps',
							'MIT sync server on SQLite or PostgreSQL + S3; zero seat caps',
							'Docker Compose (Postgres + pgvector + Redis + S3/R2); free tier capped at 10 seats/workspace',
						],
						[
							'Storage format',
							'Plain Markdown (.md) files in one folder; disposable external SQLite cache',
							'SQLite + Yjs binary CRDTs (.affine backup files); page export to .md',
						],
						[
							'External editors & Git',
							'Direct live editing and clean Git diffs; unchanged notes stay byte-for-byte identical',
							'No live .md folder editing; bulk Markdown export needs external scripts',
						],
						[
							'Encryption & sync',
							'Zero-knowledge E2EE on hosted and self-hosted sync',
							'Encrypted in transit and on server; no zero-knowledge E2EE',
						],
						[
							'2026 pricing',
							'Free unlimited desktop; hosted E2EE $0 (100 MB), $4/mo yr Standard, $8/mo yr Plus; $0 self-host',
							'Free $0 (10 GB, 3 members, 3 devices); Pro ~$6.75/mo yr ($7.99 mo); Team ~$10–$12/seat/mo; Believer $499.99; AI add-on ~$8.90/mo yr',
						],
						[
							'Desktop architecture',
							'Native Rust + egui (eframe); fast startup and lower RAM footprint',
							'Electron + BlockSuite web canvas runtime',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in Wasm plugins: Tasks (Today, Next 7 days, All, My lists), Projects (Board, List, Files), Calendar',
							'Document checklists, Journals, and BlockSuite tables inside pages',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription straight to Markdown',
							'None built in',
						],
						[
							'AI, MCP & long-running agents',
							'Built-in AI chat, local noura mcp, and Orbs (Markdown memory, schedules/events, Grants, Rule of Two; BYOK, ChatGPT Plus/Pro, Ollama) included free',
							'Native affine-mcp-server + self-hosted BYOK; hosted AFFiNE AI add-on ~$8.90/mo yr; request-driven assistant',
						],
						[
							'Whiteboards & visual canvas',
							'Markdown-first workspace; no built-in infinite whiteboard today',
							'Built-in Miro-style Edgeless infinite whiteboards paired with every doc',
						],
						[
							'Platforms',
							'Native macOS, Windows, and Linux (iOS & Android on roadmap)',
							'macOS, Windows, Linux, Web, iOS, and Android',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which workspace fits how you work',
				paragraphs: [
					'Choose AFFiNE if Miro-style infinite Edgeless whiteboards sit at the center of your workflow, if you need mobile and web access right now, or if a free 10 GB cloud tier for up to 3 people matches your team.',
					'Choose Noura if you want ordinary plain Markdown files on disk that Git and external editors can modify directly, an unsplit MIT desktop app and sync server with zero self-hosted seat caps, zero-knowledge end-to-end encryption, native Rust performance, built-in offline dictation and meeting transcription, sandboxed WebAssembly plugins, and persistent Orbs agents with runtime Grants and Rule of Two safety.',
					'To try Noura with existing notes, export pages from AFFiNE as Markdown into a folder, open that folder directly in Noura on macOS, Windows, or Linux, and turn on the plugins you want in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'AFFiNE excels at hybrid documents and Miro-style Edgeless whiteboards, while storing local workspaces in SQLite and Yjs binary CRDTs (.affine files) instead of editable plain Markdown folders.',
			'AFFiNE splits its MIT frontend from an EE-licensed backend capped at 10 free self-hosted seats per workspace and lacks zero-knowledge E2EE; Noura ships both its Rust desktop app and E2EE sync server under unsplit MIT with zero seat caps.',
			'Noura includes offline Dictation, Meeting Transcription, sandboxed Wasm plugins, local Ollama/BYOK support, and scheduled Orbs agents with signed Grants and Rule of Two checks at no AI add-on fee.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Notion',
				href: '/blog/noura-vs-notion/',
			},
			{
				label: 'Self-host encrypted Markdown sync',
				href: '/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Why SQLite is a disposable cache in Noura',
				href: '/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Best Notion alternatives',
				href: '/blog/best-notion-alternatives/',
			},
		],
		faqs: [
			{
				question: 'Does AFFiNE store local workspaces as plain Markdown files?',
				answer:
					'No. AFFiNE saves local workspaces in SQLite databases with Yjs binary CRDTs and creates .affine backup files. You can export individual pages as Markdown from desktop or web, while Noura stores every note, task, project, calendar entry, transcript, and Orb directly as plain .md files in your folder.',
			},
			{
				question: 'Is AFFiNE’s self-hosted backend fully MIT open source?',
				answer:
					'No. AFFiNE’s frontend and BlockSuite editor are MIT-licensed, while its backend server (packages/backend/server) uses the source-available AFFiNE EE License, which caps free self-hosting at 10 seats per workspace and requires a commercial agreement to scale further. Noura releases both its desktop client and its official sync server under the MIT license with zero seat caps.',
			},
			{
				question: 'Does AFFiNE offer zero-knowledge end-to-end encryption for cloud sync?',
				answer:
					'No. AFFiNE encrypts cloud data in transit and on the server, without zero-knowledge end-to-end encryption. Noura encrypts synced workspace files and attachments on your device before upload on both hosted plans and self-hosted instances.',
			},
			{
				question: 'How do Noura Orbs compare to AFFiNE AI and affine-mcp-server?',
				answer:
					'AFFiNE provides a native affine-mcp-server for external MCP clients, self-hosted BYOK support, and a paid AFFiNE AI cloud add-on (~$8.90/mo billed yearly) focused on interactive assistance. Noura includes local noura mcp plus persistent Orbs agents defined in Markdown that run on schedules or workspace events, keep plain Markdown memory, and enforce signed per-device Grants and Rule of Two checks with BYOK, ChatGPT Plus/Pro, or local Ollama models.',
			},
			{
				question: 'Which platforms do AFFiNE and Noura support in 2026?',
				answer:
					'AFFiNE runs on macOS, Windows, Linux, Web, iOS, and Android today. Noura ships native Rust desktop apps for macOS, Windows, and Linux today, with iOS and Android apps planned on the roadmap.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-affine',
		title:
			'Noura vs AFFiNE : Markdown brut, synchro MIT sans plafond et Orbs',
		metaTitle: 'Noura vs AFFiNE : Markdown, MIT et Orbs | Noura',
		description:
			'Comparez Noura et AFFiNE : fichiers Markdown contre bases .affine, licence MIT face à la limite EE de 10 sièges, E2EE, tarifs 2026, transcription et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'AFFiNE réunit documents par blocs, tableaux et tableaux blancs infinis façon Miro dans un espace local doté de 10 Go gratuits en ligne et d’un serveur MCP natif. Noura suit une voie plus simple et plus ouverte : des fichiers Markdown ordinaires dans un seul dossier, une application Rust et un serveur de synchro tous deux sous licence MIT sans plafond de sièges, un chiffrement de bout en bout zéro-connaissance, la transcription hors ligne et des agents Orbs persistants.',
		heroVisual: {
			src: '/blog/noura-vs-affine.webp',
			alt: 'Visuel comparatif Noura et AFFiNE présentant les icônes des deux applications côte à côte',
			caption:
				'AFFiNE mêle documents par blocs et tableaux blancs infinis dans des bases CRDT SQLite. Noura range notes, tâches, projets, calendrier, transcriptions et mémoire d’agents en fichiers Markdown dans un seul dossier.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'affine-strengths-and-file-format',
				heading:
					'Le tableau blanc hybride d’AFFiNE face au stockage réel sur disque',
				paragraphs: [
					'AFFiNE s’est fait remarquer en réunissant pages par blocs, tableaux structurés et tableau blanc infini Edgeless façon Miro dans un même éditeur motorisé par BlockSuite. Basculer un document en toile visuelle prend un clic, les espaces locaux sont gratuits sans limite et l’offre cloud gratuite inclut 10 Go de stockage pour jusqu’à 3 membres sur 3 appareils.',
					'AFFiNE soigne aussi l’outillage technique et l’auto-hébergement. Vous pouvez déployer son serveur via Docker Compose (avec PostgreSQL et pgvector, Redis et un stockage objet S3 ou Cloudflare R2), brancher vos propres clés API en auto-hébergement et connecter des clients externes via son serveur MCP natif (affine-mcp-server).',
					'La limite apparaît dès qu’on ouvre le dossier sur son disque. AFFiNE stocke ses espaces locaux dans des bases SQLite contenant des mises à jour binaires CRDT Yjs et regroupe les sauvegardes complètes en fichiers .affine. Impossible de les lire ou de les modifier directement dans VS Code, Neovim ou Git. On peut exporter des pages individuelles en Markdown depuis le bureau ou le web, mais l’export complet en Markdown demande des scripts tiers et aplatit les tableaux blancs Edgeless.',
				],
				figure: {
					src: '/blog/apps/affine.webp',
					alt: 'Espace de travail bureau AFFiNE en thème sombre communautaire affichant la barre latérale, le document Getting Started et un tableau de blocs',
					caption:
						'Espace de travail bureau AFFiNE en thème sombre communautaire avec sa barre latérale, son document Getting Started et un tableau de blocs.',
					width: 1440,
					height: 1000,
				},
			},
			{
				id: 'plain-markdown-and-native-rust',
				heading:
					'Des fichiers Markdown dans un seul dossier et un client Rust léger',
				paragraphs: [
					'Noura enregistre chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et discussion IA en fichier .md ordinaire dans le dossier de votre choix. Vous pouvez suivre ce dossier dans Git, lancer ripgrep dessus, ouvrir une note dans Neovim ou VS Code, ou copier tout le répertoire sur un disque externe sans étape d’export.',
					'Les notes inchangées restent identiques octet pour octet à l’ouverture comme à la fermeture, et des identifiants stables survivent aux déplacements et renommages dans Noura ou votre gestionnaire de fichiers. Noura s’appuie bien sur SQLite pour la recherche plein texte, strictement hors du dossier de travail comme simple cache jetable : supprimez chaque fichier index.sqlite sur disque et Noura reconstruit exactement le même état depuis vos fichiers Markdown.',
					'L’empreinte mémoire sur ordinateur diffère nettement. AFFiNE emballe son moteur de toile web dans Electron, ce qui fait grimper la RAM dès que plusieurs documents et tableaux blancs restent ouverts. Noura est écrit nativement en Rust avec egui (via eframe) pour macOS, Windows et Linux, avec un démarrage rapide et une consommation mémoire réduite.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque note, tâche, fiche de projet, entrée de calendrier et transcription dans Noura correspond directement à un fichier Markdown ordinaire sur votre disque.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'split-licensing-self-hosting-and-e2ee',
				heading:
					'Licence MIT intégrale, auto-hébergement léger et chiffrement E2EE',
				paragraphs: [
					'Beaucoup pensent qu’AFFiNE est entièrement sous licence MIT parce que son interface et l’éditeur BlockSuite le sont. En réalité, AFFiNE repose sur une licence scindée : son serveur backend dans packages/backend/server est en source disponible sous licence AFFiNE EE. L’auto-hébergement gratuit est plafonné à 10 sièges par espace de travail, et tout usage commercial ou déploiement au-delà exige un accord payant.',
					'Déployer le serveur d’AFFiNE implique aussi d’administrer PostgreSQL avec l’extension pgvector, Redis et un stockage objet S3 en plus des conteneurs applicatifs. Côté cloud hébergé, AFFiNE chiffre les échanges en transit et les données côté serveur, sans chiffrement de bout en bout zéro-connaissance.',
					'Noura publie les deux volets sous licence MIT : l’application de bureau Rust et le binaire officiel du serveur de synchronisation. L’auto-hébergement ne comporte aucun plafond de sièges ni frais de licence. Sur un petit VPS ou un serveur domestique, le serveur de synchro de Noura tourne sur une simple base SQLite intégrée, sans Redis ni base vectorielle, et passe à PostgreSQL et au stockage S3 lorsque vous avez besoin de plusieurs nœuds. Chaque espace synchronisé est chiffré de bout en bout sur votre appareil avant l’envoi, si bien que ni nos serveurs hébergés ni un VPS auto-hébergé ne peuvent lire vos fichiers.',
				],
			},
			{
				id: 'plugins-tasks-and-offline-transcription',
				heading:
					'Extensions WebAssembly isolées, Tâches intégrées et transcription hors ligne',
				paragraphs: [
					'AFFiNE propose des listes à cocher, des journaux et des vues tableaux dans les pages, mais aucune dictée vocale ni transcription de réunions hors ligne. Étendre l’application impose de travailler dans la pile web de BlockSuite plutôt que d’activer des modules de bureau isolés.',
					'Noura garde un noyau Rust minimal : sûreté des fichiers locaux, recherche plein texte, éditeur Markdown visuel et noyau vocal local. Chaque fonction au-delà des notes est une extension WebAssembly optionnelle et remplaçable dans Wasmtime, soumise à la même frontière de permissions que les extensions tierces en Rust ou TypeScript. Activez uniquement l’utile dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Tâches apporte les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Tout (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets structure les chantiers en vues Tableau (Board), Liste (List) et Fichiers (Files) sur le même dossier Markdown.',
					'Calendrier affiche les grilles mois, semaine et jour avec vos tâches datées sans bricolage externe.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système hors ligne et écrivent une transcription Markdown propre directement dans votre dossier, sans envoi infonuagique.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Extension native Tâches de Noura affichant les vues Aujourd’hui, 7 prochains jours, Tout et Mes listes dans l’application Rust',
					caption:
						'Noura Tâches fonctionne comme une extension WebAssembly intégrée avec une interface native adossée à des fichiers Markdown.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-affine-ai-and-mcp',
				heading:
					'Agents durables (Orbs) face à AFFiNE AI et affine-mcp-server',
				paragraphs: [
					'AFFiNE part avec de bons atouts côté IA : affine-mcp-server permet aux clients MCP externes d’interroger vos documents, et l’auto-hébergement accepte vos propres clés API (BYOK). Sur AFFiNE Cloud, l’assistant intégré passe par l’option payante AFFiNE AI autour de 8,90 $/mois en annuel, et l’interaction reste réactive à vos demandes ponctuelles.',
					'En 2026, le travail quotidien avec l’IA dépasse le simple chat pour aller vers des agents persistants qui gardent une mémoire et tournent selon un horaire ou un événement. Beaucoup hésitent encore entre entretenir un démon local artisanal comme OpenClaw ou confier fichiers et accès à des machines virtuelles hébergées comme Claude Duet, Grok Bot, Meta Muse ou Manus. Lorsque Manus a dû effacer des mois de données utilisateurs en 2026 lors du dénouement de son rachat par Meta, le risque de laisser sa mémoire de travail sur la VM d’un fournisseur est apparu au grand jour.',
					'Noura intègre des agents persistants directement dans votre dossier Markdown avec les Orbs. Un Orb est un fichier Markdown décrivant ses consignes, qui conserve sa mémoire longue en Markdown à côté de vos notes et s’exécute à la demande, selon un calendrier ou sur un événement du dossier (par exemple dès qu’une transcription de réunion se termine).',
					'Les garde-fous résident dans le moteur Rust plutôt que dans un prompt. Des autorisations signées par appareil (Grants) délimitent les dossiers, outils et hôtes réseau accessibles à chaque Orb. Dès qu’une exécution lit une entrée externe non fiable (web, édition partagée ou retour d’outil), Noura applique la règle de deux (Rule of Two) et suspend tout appel sortant avant qu’un texte de votre dossier ne quitte l’appareil. Les Orbs fonctionnent avec vos clés API (BYOK), une session ChatGPT Plus/Pro ou des modèles locaux Ollama sans option payante, et les agents externes passent par noura mcp en local ou modifient le dossier directement.',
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
				id: 'pricing-and-platforms-2026',
				heading: 'Tarifs 2026 et plateformes disponibles',
				paragraphs: [
					'Le forfait cloud gratuit d’AFFiNE se montre généreux sur l’espace : 10 Go, jusqu’à 3 membres et 3 appareils à 0 $. Au-dessus, Pro revient à environ 6,75 $/mois en facturation annuelle (7,99 $/mois au mois) pour 100 Go, Team autour de 10–12 $/siège/mois et le forfait à vie Believer à 499,99 $. L’option AFFiNE AI s’ajoute à environ 8,90 $/mois en annuel, tandis que l’auto-hébergement gratuit s’arrête à 10 sièges par espace sous licence EE.',
					'L’application de bureau Rust de Noura sous licence MIT est gratuite et illimitée hors ligne, sans compte, sans plafond de blocs ni supplément IA. Pour la synchronisation chiffrée de bout en bout hébergée, Noura propose Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres). L’auto-hébergement du serveur MIT officiel coûte 0 $ en licence quelle que soit la taille de l’équipe.',
					'La couverture de plateformes reste le compromis le plus clair aujourd’hui. AFFiNE fonctionne dès maintenant sur macOS, Windows, Linux, le Web, iOS et Android. Noura tourne nativement sur macOS, Windows et Linux dès aujourd’hui, tandis que les applications iOS et Android suivent sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs AFFiNE',
				paragraphs: [
					'Les deux espaces misent sur le travail local sur ordinateur et sur MCP. Ils divergent sur les fichiers Markdown bruts, la licence du serveur, le chiffrement de bout en bout, les tableaux blancs et les agents persistants.',
				],
				table: {
					headers: ['Critère', 'Noura', 'AFFiNE'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT intégrale (application de bureau et serveur de synchro)',
							'Scindée : frontend/BlockSuite en MIT ; serveur backend sous licence AFFiNE EE (source disponible)',
						],
						[
							'Auto-hébergement et sièges',
							'Serveur MIT sur SQLite ou PostgreSQL + S3 ; aucun plafond de sièges',
							'Docker Compose (Postgres + pgvector + Redis + S3/R2) ; gratuit plafonné à 10 sièges/espace',
						],
						[
							'Format de stockage',
							'Fichiers Markdown (.md) dans un dossier ; cache SQLite externe jetable',
							'SQLite + CRDT binaires Yjs (sauvegardes .affine) ; export de pages en .md',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe et diffs Git propres ; notes inchangées identiques octet pour octet',
							'Pas d’édition directe en .md ; l’export massif en Markdown exige des scripts tiers',
						],
						[
							'Chiffrement et synchro',
							'Chiffrement E2EE zéro-connaissance hébergé ou auto-hébergé',
							'Chiffrement en transit et côté serveur ; pas de E2EE zéro-connaissance',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité ; E2EE hébergée 0 $ (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus ; 0 $ auto-hébergé',
							'Gratuit 0 $ (10 Go, 3 membres, 3 appareils) ; Pro ~6,75 $/mois an (7,99 $ mois) ; Team ~10–12 $/siège/mois ; Believer 499,99 $ ; option IA ~8,90 $/mois an',
						],
						[
							'Architecture bureau',
							'Rust natif + egui (eframe) ; démarrage rapide et RAM réduite',
							'Electron + moteur web BlockSuite',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm intégrées : Tâches (Aujourd’hui, 7 jours, Tout, Mes listes), Projets (Tableau, Liste, Fichiers), Calendrier',
							'Listes à cocher, Journaux et tableaux BlockSuite dans les pages',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées vers Markdown',
							'Aucune fonction intégrée',
						],
						[
							'IA, MCP et agents durables',
							'Chat IA, noura mcp local et Orbs (mémoire Markdown, horaires/événements, Grants, règle de deux ; BYOK, ChatGPT Plus/Pro, Ollama) inclus gratuitement',
							'affine-mcp-server natif + BYOK auto-hébergé ; option AFFiNE AI hébergée ~8,90 $/mois an ; assistant à la demande',
						],
						[
							'Tableaux blancs visuels',
							'Espace centré sur Markdown ; pas de tableau blanc infini intégré',
							'Tableaux blancs infinis Edgeless façon Miro couplés à chaque document',
						],
						[
							'Plateformes',
							'macOS, Windows et Linux natifs (iOS et Android sur la feuille de route)',
							'macOS, Windows, Linux, Web, iOS et Android',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon de travailler',
				paragraphs: [
					'Choisissez AFFiNE si les tableaux blancs infinis Edgeless façon Miro occupent le cœur de votre travail, si vous avez besoin du mobile et du web dès aujourd’hui ou si un forfait cloud gratuit de 10 Go jusqu’à 3 personnes correspond à votre équipe.',
					'Choisissez Noura si vous voulez des fichiers Markdown ordinaires sur disque éditables dans Git et vos éditeurs habituels, une application et un serveur sous licence MIT sans plafond de sièges en auto-hébergement, un chiffrement de bout en bout zéro-connaissance, la légèreté du Rust natif, la dictée et la transcription de réunions hors ligne, des extensions WebAssembly isolées et des agents Orbs encadrés par des Grants et la règle de deux.',
					'Pour essayer Noura avec vos notes existantes, exportez vos pages AFFiNE en Markdown dans un dossier, ouvrez ce dossier directement dans Noura sur macOS, Windows ou Linux, puis activez les extensions utiles dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'AFFiNE brille par ses documents hybrides et ses tableaux blancs infinis Edgeless, mais enregistre ses espaces locaux en SQLite et CRDT binaires Yjs (fichiers .affine) plutôt qu’en dossiers Markdown éditables.',
			'AFFiNE sépare son frontend MIT d’un serveur sous licence EE plafonné à 10 sièges gratuits par espace en auto-hébergement et sans chiffrement E2EE ; Noura publie son client Rust et son serveur E2EE sous licence MIT intégrale sans limite de sièges.',
			'Noura inclut sans option payante la dictée et la transcription hors ligne, les extensions WebAssembly, Ollama/BYOK et les agents planifiés Orbs sécurisés par Grants signés et règle de deux.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Notion',
				href: '/fr/blog/noura-vs-notion/',
			},
			{
				label: 'Auto-héberger sa synchro Markdown chiffrée',
				href: '/fr/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Pourquoi SQLite reste un cache jetable dans Noura',
				href: '/fr/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Meilleures alternatives à Notion',
				href: '/fr/blog/best-notion-alternatives/',
			},
		],
		faqs: [
			{
				question:
					'AFFiNE enregistre-t-il les espaces locaux en fichiers Markdown ordinaires ?',
				answer:
					'Non. AFFiNE enregistre ses espaces locaux dans des bases SQLite contenant des CRDT binaires Yjs et génère des sauvegardes au format .affine. On peut exporter des pages individuelles en Markdown sur bureau ou web, alors que Noura stocke directement chaque note, tâche, projet, entrée de calendrier, transcription et Orb en fichier .md ordinaire dans votre dossier.',
			},
			{
				question:
					'Le serveur auto-hébergé d’AFFiNE est-il entièrement sous licence MIT ?',
				answer:
					'Non. Le frontend et l’éditeur BlockSuite d’AFFiNE sont sous licence MIT, mais le serveur backend (packages/backend/server) relève de la licence AFFiNE EE en source disponible, avec un plafond gratuit de 10 sièges par espace en auto-hébergement et un contrat commercial au-delà. Noura publie son client de bureau et son serveur de synchro officiel sous licence MIT sans aucune limite de sièges.',
			},
			{
				question:
					'AFFiNE propose-t-il un chiffrement de bout en bout zéro-connaissance dans le cloud ?',
				answer:
					'Non. AFFiNE chiffre les données en transit et côté serveur, sans chiffrement de bout en bout zéro-connaissance. Noura chiffre les fichiers et pièces jointes sur votre appareil avant l’envoi, aussi bien sur ses forfaits hébergés que sur un serveur auto-hébergé.',
			},
			{
				question:
					'Comment les Orbs de Noura se comparent-ils à AFFiNE AI et à affine-mcp-server ?',
				answer:
					'AFFiNE propose un serveur affine-mcp-server natif pour les clients MCP externes, le BYOK en auto-hébergement et une option cloud payante AFFiNE AI (~8,90 $/mois annuel) centrée sur l’assistance interactive. Noura réunit noura mcp en local et des agents Orbs persistants définis en Markdown qui tournent sur horaires ou événements, gardent leur mémoire en Markdown et appliquent des Grants signés et la règle de deux avec BYOK, ChatGPT Plus/Pro ou Ollama.',
			},
			{
				question:
					'Quelles plateformes AFFiNE et Noura prennent-ils en charge en 2026 ?',
				answer:
					'AFFiNE fonctionne aujourd’hui sur macOS, Windows, Linux, le Web, iOS et Android. Noura propose des applications de bureau natives en Rust pour macOS, Windows et Linux dès maintenant, avec iOS et Android sur la feuille de route.',
			},
		],
	},
};
