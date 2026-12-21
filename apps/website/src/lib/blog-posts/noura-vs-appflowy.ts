import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-appflowy',
		title:
			'Noura vs. AppFlowy: Plain Markdown, Uncapped MIT Sync, and Free Local AI',
		metaTitle: 'Noura vs. AppFlowy: Markdown, MIT Sync & Local AI | Noura',
		description:
			'Compare Noura and AppFlowy on plain Markdown vs. SQLite blobs, MIT vs. 1-seat commercial self-hosting, E2EE sync, free Ollama and Orbs, and 2026 pricing.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'AppFlowy pairs a Rust core with a Flutter interface to recreate Notion’s docs, Kanban boards, grid databases, and calendar views across desktop, mobile, and Web. Noura trades relational grids for ordinary plain Markdown files on disk, an unsplit MIT desktop app and sync server with zero seat paywalls, zero-knowledge end-to-end encryption, offline transcription, and free local Ollama and Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-appflowy.webp',
			alt: 'Noura vs. AppFlowy comparison graphic showing the Noura and AppFlowy app icons side by side',
			caption:
				'AppFlowy brings Notion-style databases and docs to Flutter and SQLite with a commercial self-hosted server. Noura stores your whole workspace as plain Markdown files under the MIT license.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'appflowy-strengths-and-storage',
				heading: 'AppFlowy’s Notion-style databases vs. how your files live on disk',
				paragraphs: [
					'AppFlowy is one of the closest open-core matches to Notion’s everyday layout. Built on a Rust backend and a Flutter interface, it gives you nested documents, grid databases, Kanban boards, charts, and calendar views across macOS, Windows, Linux, iOS, Android, and Web, alongside local rolling backups when you work offline.',
					'AppFlowy also supports local models through its Vault Workspace add-on for Ollama and LM Studio, and developers can connect external tools via community or containerized MCP servers.',
					'Where AppFlowy diverges from a plain-file workspace is on disk. AppFlowy stores documents and databases inside embedded SQLite files and CRDT binary blobs in its data directory. You can export individual pages to Markdown and tables to CSV, or zip a workspace backup, while everyday editing in VS Code, Neovim, Git, or local scripts cannot operate directly on live .md files.',
				],
				figure: {
					src: '/blog/apps/appflowy.webp',
					alt: 'AppFlowy desktop interface showing the workspace sidebar beside a Release Review document with blocker charts and an AI summary block',
					caption:
						'AppFlowy desktop workspace showing its sidebar next to a Release Review page with embedded charts and an AI summary column.',
					width: 1920,
					height: 1110,
				},
			},
			{
				id: 'plain-markdown-folder-and-rust-ui',
				heading: 'Real Markdown files in one folder and a native Rust interface',
				paragraphs: [
					'Noura keeps every note, task, project brief, calendar record, meeting transcript, and AI conversation as a plain .md file inside one folder on your drive. No export step sits between you and your writing: open any file in another editor, version the folder in Git, or sync a backup with rsync.',
					'Unchanged notes remain byte-for-byte identical when opened, viewed, and closed, and stable object IDs survive file moves and renames inside Noura or Finder. Noura uses SQLite strictly outside the workspace folder as a disposable full-text search cache. Delete every index.sqlite file on disk and Noura rebuilds the exact same workspace state from your Markdown files.',
					'Both tools use Rust under the hood, while their UI layers differ: AppFlowy draws its interface with Flutter, whereas Noura pairs its Rust core with egui (via eframe) for a direct, lightweight native desktop binary on macOS, Windows, and Linux.',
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
				id: 'license-split-and-self-hosting-seats',
				heading: 'AppFlowy’s 1-seat commercial server vs. Noura’s MIT E2EE sync',
				paragraphs: [
					'Licensing is the sharpest gap between the two projects in 2026. AppFlowy’s client is licensed under AGPL-3.0, while its original open-source AppFlowy-Cloud repository was archived and replaced by AppFlowy-SelfHost-Commercial under a commercial license. Free self-hosting on that server is strictly limited to 1 user seat (plus up to 3 guests), so even a two-person household or small team hits a commercial seat paywall on their own hardware.',
					'Noura keeps both the desktop application and the official sync server under the MIT license with zero seat paywalls. Run sync-server on a $5 VPS using a single embedded SQLite database for personal or small-team sync, or point it at PostgreSQL and S3-compatible object storage when you want multi-node scaling.',
					'Encryption is built in from the start. Noura encrypts workspace files and attachments on your device before upload, so both hosted plans and self-hosted sync servers store ciphertext only. Standard AppFlowy Cloud sync relies on transport and server-side storage security rather than zero-knowledge end-to-end encryption.',
				],
			},
			{
				id: 'plugins-calendar-and-offline-transcription',
				heading:
					'Sandboxed WebAssembly plugins, built-in Calendar, and offline transcription',
				paragraphs: [
					'AppFlowy covers structured grids, Kanban boards, and calendar views well, though it ships without built-in offline dictation or meeting transcription and without a sandboxed WebAssembly plugin boundary.',
					'Noura uses a small native Rust core for files, search, the WYSIWYG Markdown editor, and the local speech kernel. Every workflow beyond notes ships as an optional, replaceable WebAssembly plugin running inside Wasmtime on the same capability boundary available to third-party Rust and TypeScript plugins. Toggle what each folder uses in Settings > Plugins:',
				],
				bullets: [
					'Calendar renders month, week, and day grids alongside dated tasks without external calendar connectors.',
					'Tasks provides Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links to workspace notes.',
					'Projects organizes multi-step work across Board, List, and Files views backed by the same plain Markdown folder.',
					'Dictation and Meeting Transcription capture microphone or system audio locally offline and save clean Markdown transcripts straight into your folder with zero cloud upload.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura native Calendar plugin showing a full desktop schedule grid backed by workspace Markdown files',
					caption:
						'Noura Calendar runs as a first-party WebAssembly plugin with native desktop schedule views stored as ordinary files in your folder.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'free-local-ai-and-orbs-vs-vault-addon',
				heading: 'Free Ollama and Orbs agents vs. paid Vault Workspace and AI Max',
				paragraphs: [
					'AppFlowy splits AI access across paid tiers. Cloud Free includes roughly 10 AI responses. Unlimited hosted AI requires the AI Max add-on at roughly $8/user/mo, and unlocking local Ollama or LM Studio models through AppFlowy’s Vault Workspace add-on costs roughly $6/user/mo billed yearly. External MCP integration also relies on community or containerized MCP servers rather than a built-in local binary.',
					'Everyday AI work in 2026 has moved beyond asking an in-doc assistant to summarize a page. People want long-running agents that keep persistent memory and run on schedules or events. Right now many teams feel forced to pick between maintaining a DIY local daemon like OpenClaw or handing working files and credentials to cloud VMs like Claude Duet, Grok Bot, Meta Muse, and Manus. When Manus had to wipe months of user data during its 2026 Meta acquisition unwind, it proved why leaving agent memory on a vendor’s VM is fragile.',
					'Noura includes local Ollama models, BYOK API keys, ChatGPT Plus/Pro sign-in, a built-in local noura mcp server, and long-running Orbs agents free inside the MIT desktop app. An Orb is an ordinary Markdown file with instructions, keeps its persistent memory as Markdown beside your notes, and runs on demand, on a schedule, or when a workspace event fires (such as a newly finished meeting transcript).',
					'Noura’s Rust runtime enforces permission boundaries directly. Each Orb operates under signed per-device Grants limiting folders, tools, and network hosts. Whenever a run reads untrusted external data from the web, a shared edit, or a tool response, Noura applies the Rule of Two and pauses outbound network calls before workspace text can leave your device.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura includes local Ollama support, BYOK, ChatGPT Plus/Pro sign-in, and scheduled Orbs agents free in the MIT desktop app under signed Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'pricing-and-platforms-2026',
				heading: '2026 pricing and platform trade-offs',
				paragraphs: [
					'AppFlowy’s Cloud Free tier gives you 2 members, 5 GB of storage, and around 10 AI responses. AppFlowy Pro costs $10–$12/member/mo billed yearly (around $16/mo monthly). Adding AI Max adds roughly $8/user/mo, and adding Vault Workspace for local Ollama/LM Studio models costs roughly $6/user/mo billed yearly. Self-hosting via AppFlowy-SelfHost-Commercial gives you 1 free user seat and up to 3 guests before commercial licensing kicks in.',
					'Noura’s native Rust desktop app is free, MIT open source, and unlimited offline with no account and no add-on charge for local Ollama or BYOK models. Hosted end-to-end encrypted sync starts with Free ($0, 100 MB, 1 workspace, up to 4 members), followed by Standard ($4/mo billed yearly or $5/mo monthly, 1 GB, up to 20 members) and Plus ($8/mo yearly or $10/mo monthly, 10 GB, 10 workspaces, up to 20 members). Self-hosting the official MIT sync server has zero license fees and zero seat limits.',
					'On platform reach, AppFlowy has the wider lineup today: macOS, Windows, Linux, Web, iOS, and Android. Noura ships native desktop builds for macOS, Windows, and Linux right now, with iOS and Android clients ahead on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. AppFlowy',
				paragraphs: [
					'Both apps use Rust for local responsiveness and aim to replace closed SaaS workspaces. They diverge sharply on plain Markdown files, self-hosting licenses, zero-knowledge encryption, and paid vs. free local AI.',
				],
				table: {
					headers: ['Capability', 'Noura', 'AppFlowy'],
					rows: [
						[
							'License & source',
							'Unsplit MIT open source (desktop app and sync server)',
							'Open-core split: AGPL-3.0 client; archived AppFlowy-Cloud replaced by commercial AppFlowy-SelfHost-Commercial',
						],
						[
							'Self-hosting & seat limits',
							'MIT sync server (SQLite or PostgreSQL + S3); zero seat caps',
							'AppFlowy-SelfHost-Commercial; free tier strictly 1 user seat + 3 guests',
						],
						[
							'Storage format',
							'Plain Markdown (.md) files in one folder; disposable external SQLite cache',
							'Embedded SQLite + CRDT binary blobs; manual page export to .md and grids to .csv',
						],
						[
							'External editors & Git',
							'Direct live editing and clean Git diffs; unchanged notes stay byte-for-byte identical',
							'No direct live .md folder editing; backups rely on local snapshots or zip archives',
						],
						[
							'Encryption & sync',
							'Zero-knowledge E2EE by default on hosted and self-hosted sync',
							'Standard cloud/self-hosted sync without zero-knowledge E2EE by default',
						],
						[
							'2026 pricing',
							'Free unlimited desktop; hosted E2EE $0 (100 MB), $4/mo yr Standard, $8/mo yr Plus; $0 self-host',
							'Cloud Free $0 (2 members, 5 GB, ~10 AI responses); Pro $10–$12/member/mo yr (~$16 mo); AI Max ~$8/user/mo; Vault ~$6/user/mo yr',
						],
						[
							'Local AI & agents',
							'Free Ollama, BYOK, ChatGPT Plus/Pro, and long-running Orbs (Markdown memory, schedules/events, Grants, Rule of Two)',
							'Vault Workspace add-on (~$6/user/mo yr) for local Ollama/LM Studio; AI Max (~$8/user/mo) for hosted AI',
						],
						[
							'MCP support',
							'Built-in local noura mcp over shared Rust services + direct disk access',
							'Community and containerized MCP servers',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in Wasm plugins: Tasks, Projects (Board, List, Files), Calendar (month, week, day)',
							'Notion-style grid databases, Kanban boards, charts, and calendar views',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription straight to Markdown',
							'None built in',
						],
						[
							'Extensibility',
							'Sandboxed WebAssembly plugins (Rust or TypeScript SDK) toggled per folder',
							'No sandboxed Wasm plugin platform; fork or customize Flutter/Rust source',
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
					'Choose AppFlowy if you rely heavily on Notion-style relational grid databases, embedded charts, and multi-view tables, or if you need iOS, Android, and Web access today.',
					'Choose Noura if you want ordinary plain Markdown files on disk that work directly with Git and external editors, an unsplit MIT desktop app and sync server with zero seat paywalls, zero-knowledge end-to-end encryption by default, free local Ollama and long-running Orbs agents without a $6/mo Vault add-on, built-in offline dictation and meeting transcription, and sandboxed WebAssembly plugins.',
					'To test Noura with your current AppFlowy workspace, export your documents as Markdown (and any tables as CSV) into a folder on disk, open that folder in Noura on macOS, Windows, or Linux, and turn on the plugins you want in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'AppFlowy archives its original open-source cloud in favor of AppFlowy-SelfHost-Commercial, which caps free self-hosting at 1 user seat and 3 guests; Noura ships both its Rust desktop app and E2EE sync server under unsplit MIT with zero seat caps.',
			'AppFlowy stores data inside embedded SQLite and CRDT blobs and charges roughly $6/user/mo yearly for its Vault Workspace local AI add-on; Noura uses plain Markdown files on disk and includes Ollama, BYOK, local MCP, and Orbs agents free.',
			'Noura adds built-in offline Dictation, Meeting Transcription, sandboxed Wasm plugins, and zero-knowledge E2EE sync, while AppFlowy leads today on Notion-style relational databases and iOS/Android/Web coverage.',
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
				question: 'Can I self-host AppFlowy for a small team for free?',
				answer:
					'No. AppFlowy archived the original AppFlowy-Cloud repository and replaced it with AppFlowy-SelfHost-Commercial under a commercial license, limiting free self-hosting strictly to 1 user seat plus up to 3 guests. Noura’s MIT sync server has zero seat caps and runs on SQLite or PostgreSQL at no license cost.',
			},
			{
				question: 'Does AppFlowy store plain Markdown files on disk like Noura?',
				answer:
					'No. AppFlowy saves workspaces inside embedded SQLite databases and CRDT blobs in its data directory. You can export pages to Markdown and databases to CSV, whereas Noura reads and writes ordinary .md files directly in your folder with no export step.',
			},
			{
				question: 'Do I need a paid add-on to use local Ollama models in Noura?',
				answer:
					'No. While AppFlowy places local Ollama and LM Studio support inside its paid Vault Workspace add-on (~$6/user/mo billed yearly), Noura includes local Ollama models, BYOK API keys, ChatGPT Plus/Pro sign-in, local noura mcp, and long-running Orbs agents free in the MIT desktop app.',
			},
			{
				question: 'How does sync encryption compare between Noura and AppFlowy?',
				answer:
					'Noura encrypts all synced workspace content and attachments on your device before upload by default, so hosted and self-hosted sync servers hold ciphertext only. AppFlowy’s standard cloud and self-hosted sync do not provide zero-knowledge end-to-end encryption by default.',
			},
			{
				question: 'Can I move my AppFlowy notes into Noura, and what about mobile apps?',
				answer:
					'Yes. Export your AppFlowy pages as Markdown (and databases as CSV) into a local folder, then open that folder directly in Noura on macOS, Windows, or Linux. Keep in mind that AppFlowy ships iOS, Android, and Web clients today, while Noura’s mobile apps are still on the roadmap.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-appflowy',
		title:
			'Noura vs AppFlowy : Markdown brut, synchro MIT illimitée et IA locale gratuite',
		metaTitle: 'Noura vs AppFlowy : Markdown, MIT et IA locale | Noura',
		description:
			'Comparez Noura et AppFlowy : Markdown contre SQLite, serveur MIT illimité face au 1 siège commercial, E2EE, Ollama et Orbs gratuits, et tarifs 2026.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'AppFlowy associe un noyau Rust et une interface Flutter pour retrouver les documents, tableaux Kanban, grilles de données et calendriers de Notion sur bureau, mobile et Web. Noura remplace les bases internes par des fichiers Markdown ordinaires sur disque, une application et un serveur sous licence MIT sans paywall par siège, un chiffrement de bout en bout zéro-connaissance, la transcription hors ligne et des agents Ollama et Orbs gratuits.',
		heroVisual: {
			src: '/blog/noura-vs-appflowy.webp',
			alt: 'Visuel comparatif Noura et AppFlowy présentant les icônes des deux applications côte à côte',
			caption:
				'AppFlowy réunit bases façon Notion et documents sous Flutter et SQLite avec un serveur auto-hébergé commercial. Noura range tout votre espace en fichiers Markdown ordinaires sous licence MIT.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'appflowy-strengths-and-storage',
				heading:
					'Les bases façon Notion d’AppFlowy face au stockage réel sur disque',
				paragraphs: [
					'AppFlowy reste l’une des alternatives open-core les plus proches de l’ergonomie de Notion. Appuyé sur un noyau Rust et une interface Flutter, il réunit documents imbriqués, bases de données en grille, tableaux Kanban, graphiques et vues calendrier sur macOS, Windows, Linux, iOS, Android et le Web, avec des sauvegardes locales tournantes en mode hors ligne.',
					'AppFlowy prend aussi en charge des modèles locaux via son option Vault Workspace compatible Ollama et LM Studio, et des serveurs MCP communautaires ou conteneurisés permettent de brancher des outils externes.',
					'La différence majeure apparaît sur votre disque. AppFlowy stocke documents et bases dans des fichiers SQLite embarqués et des blobs binaires CRDT à l’intérieur de son répertoire de données. On peut exporter des pages en Markdown, des grilles en CSV ou une archive zip, mais VS Code, Neovim, Git ou vos scripts locaux ne peuvent pas éditer directement vos fichiers .md en direct.',
				],
				figure: {
					src: '/blog/apps/appflowy.webp',
					alt: 'Interface bureau d’AppFlowy affichant la barre latérale de l’espace à côté d’un document Release Review avec graphiques et bloc de résumé IA',
					caption:
						'Interface bureau d’AppFlowy avec sa barre latérale à côté d’une page Release Review intégrant des graphiques et un résumé IA.',
					width: 1920,
					height: 1110,
				},
			},
			{
				id: 'plain-markdown-folder-and-rust-ui',
				heading:
					'De vrais fichiers Markdown dans un seul dossier et une interface Rust native',
				paragraphs: [
					'Noura enregistre chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et conversation IA en fichier .md ordinaire dans un dossier sur votre disque. Aucune étape d’export ne s’interpose : ouvrez n’importe quel fichier dans un autre éditeur, suivez le dossier dans Git ou sauvegardez-le avec rsync.',
					'Les notes inchangées restent identiques octet pour octet à l’ouverture, à l’affichage et à la fermeture, et des identifiants stables survivent aux déplacements et renommages dans Noura ou dans le Finder. Noura utilise SQLite strictement en dehors du dossier de travail comme simple cache jetable pour la recherche plein texte : supprimez chaque index.sqlite sur disque et Noura reconstruit exactement le même état depuis vos fichiers Markdown.',
					'Les deux applications s’appuient sur Rust côté moteur, mais leurs couches d’interface divergent : AppFlowy dessine son interface avec Flutter, tandis que Noura marie son noyau Rust à egui (via eframe) pour produire un binaire de bureau natif et léger sur macOS, Windows et Linux.',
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
				id: 'license-split-and-self-hosting-seats',
				heading:
					'Serveur commercial à 1 siège chez AppFlowy face au serveur MIT E2EE de Noura',
				paragraphs: [
					'La licence trace la frontière la plus nette entre les deux projets en 2026. Le client d’AppFlowy est publié sous licence AGPL-3.0, mais le dépôt open source d’origine AppFlowy-Cloud a été archivé et remplacé par AppFlowy-SelfHost-Commercial sous licence commerciale. Sur ce serveur, l’auto-hébergement gratuit est strictement limité à 1 seul siège utilisateur (plus jusqu’à 3 invités) : même un binôme ou une petite équipe tombe aussitôt sur un paywall de licence sur son propre matériel.',
					'Noura maintient à la fois l’application de bureau et le serveur de synchronisation officiel sous licence MIT, sans aucun paywall par siège. Déployez sync-server sur un VPS à 5 $ avec une seule base SQLite intégrée pour un usage solo ou une petite équipe, ou branchez-le sur PostgreSQL et un stockage objet S3 pour monter en charge sur plusieurs nœuds.',
					'Le chiffrement fonctionne par défaut dès le départ. Noura chiffre vos fichiers et pièces jointes sur votre appareil avant l’envoi, de sorte que les serveurs hébergés comme auto-hébergés ne conservent que du texte chiffré. La synchronisation standard d’AppFlowy Cloud repose sur le chiffrement en transit et côté serveur plutôt que sur un chiffrement de bout en bout zéro-connaissance par défaut.',
				],
			},
			{
				id: 'plugins-calendar-and-offline-transcription',
				heading:
					'Extensions WebAssembly isolées, Calendrier intégré et transcription hors ligne',
				paragraphs: [
					'AppFlowy couvre bien les grilles structurées, tableaux Kanban et vues calendrier, mais n’inclut ni dictée vocale ni transcription de réunions hors ligne, ni système d’extensions WebAssembly isolées.',
					'Noura repose sur un petit noyau Rust natif pour les fichiers, la recherche, l’éditeur Markdown visuel et le noyau vocal local. Chaque module au-delà des notes est une extension WebAssembly optionnelle et remplaçable dans Wasmtime, soumise à la même frontière de permissions que les extensions tierces en Rust ou TypeScript. Activez uniquement ce qui sert dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Calendrier affiche des grilles mois, semaine et jour avec vos tâches datées sans connecteurs externes.',
					'Tâches propose les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Tout (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets organise vos chantiers en vues Tableau (Board), Liste (List) et Fichiers (Files) adossées au même dossier Markdown.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système hors ligne et enregistrent une transcription Markdown propre directement dans votre dossier, sans envoi vers un nuage.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Extension native Calendrier de Noura affichant une grille d’horaire complète adossée aux fichiers Markdown du dossier',
					caption:
						'Noura Calendrier fonctionne comme une extension WebAssembly intégrée avec des vues d’agenda natives enregistrées en fichiers ordinaires dans votre dossier.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'free-local-ai-and-orbs-vs-vault-addon',
				heading:
					'Ollama et Orbs gratuits face aux options payantes Vault Workspace et AI Max',
				paragraphs: [
					'AppFlowy découpe l’accès à l’IA en options payantes. Le forfait Cloud Free limite l’usage à environ 10 réponses IA. L’IA hébergée illimitée demande l’option AI Max autour de 8 $/utilisateur/mois, et l’accès aux modèles locaux Ollama ou LM Studio via l’option Vault Workspace revient à environ 6 $/utilisateur/mois en facturation annuelle. L’intégration MCP passe quant à elle par des serveurs communautaires ou conteneurisés plutôt que par un binaire local natif.',
					'En 2026, le travail quotidien avec l’IA dépasse le simple résumé dans une page pour s’appuyer sur des agents durables qui gardent une mémoire et tournent selon un horaire ou un événement. Beaucoup se sentent encore coincés entre entretenir un démon local maison comme OpenClaw ou confier fichiers et accès à des machines virtuelles hébergées comme Claude Duet, Grok Bot, Meta Muse ou Manus. Lorsque Manus a dû effacer des mois de données utilisateurs en 2026 lors du dénouement de son rachat par Meta, la fragilité d’une mémoire d’agent hébergée sur la VM d’un fournisseur est devenue évidente.',
					'Noura inclut gratuitement dans son application de bureau MIT les modèles locaux Ollama, vos clés API (BYOK), la connexion ChatGPT Plus/Pro, le serveur local noura mcp et les agents persistants Orbs. Un Orb est un fichier Markdown décrivant ses consignes, qui conserve sa mémoire longue en Markdown à côté de vos notes et s’exécute à la demande, selon un horaire ou sur un événement du dossier (comme la fin d’une transcription de réunion).',
					'Les permissions s’appliquent directement dans le moteur Rust de Noura. Chaque Orb obéit à des autorisations signées par appareil (Grants) qui bornent ses dossiers, outils et hôtes réseau. Dès qu’une exécution lit une entrée externe non fiable (web, édition partagée ou retour d’outil), Noura applique la règle de deux (Rule of Two) et suspend tout appel réseau sortant avant qu’un texte de votre dossier ne quitte l’appareil.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface IA et Orbs de Noura travaillant directement sur les fichiers Markdown locaux sous contrôle de permissions explicites',
					caption:
						'Noura inclut gratuitement Ollama en local, BYOK, ChatGPT Plus/Pro et des agents planifiés Orbs dans l’application MIT, encadrés par des Grants signés et la règle de deux.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'pricing-and-platforms-2026',
				heading: 'Tarifs 2026 et couverture de plateformes',
				paragraphs: [
					'Le forfait Cloud Free d’AppFlowy comprend 2 membres, 5 Go de stockage et environ 10 réponses IA. AppFlowy Pro coûte 10–12 $/membre/mois en facturation annuelle (environ 16 $/mois au mois). L’option AI Max ajoute environ 8 $/utilisateur/mois, et Vault Workspace pour Ollama ou LM Studio coûte environ 6 $/utilisateur/mois en annuel. L’auto-hébergement via AppFlowy-SelfHost-Commercial offre 1 seul siège utilisateur gratuit et jusqu’à 3 invités avant de nécessiter une licence commerciale.',
					'L’application de bureau Rust de Noura est gratuite, libre sous licence MIT et illimitée hors ligne, sans compte ni supplément pour Ollama ou vos clés BYOK. La synchronisation chiffrée de bout en bout hébergée démarre à 0 $ avec Gratuit (100 Mo, 1 espace, jusqu’à 4 membres), puis Standard (4 $/mois annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres). L’auto-hébergement du serveur MIT officiel ne comporte aucun frais de licence ni plafond de sièges.',
					'Côté plateformes, AppFlowy couvre plus large aujourd’hui : macOS, Windows, Linux, le Web, iOS et Android. Noura propose des versions de bureau natives sur macOS, Windows et Linux dès maintenant, et prépare les clients iOS et Android sur sa feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs AppFlowy',
				paragraphs: [
					'Les deux outils misent sur Rust pour la réactivité locale et visent à remplacer les espaces SaaS fermés. Ils divergent nettement sur les fichiers Markdown bruts, la licence d’auto-hébergement, le chiffrement zéro-connaissance et l’IA locale gratuite ou payante.',
				],
				table: {
					headers: ['Critère', 'Noura', 'AppFlowy'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT intégrale (application de bureau et serveur de synchro)',
							'Open-core scindé : client AGPL-3.0 ; AppFlowy-Cloud archivé et remplacé par AppFlowy-SelfHost-Commercial',
						],
						[
							'Auto-hébergement et sièges',
							'Serveur MIT (SQLite ou PostgreSQL + S3) ; aucun plafond de sièges',
							'AppFlowy-SelfHost-Commercial ; gratuit strictement limité à 1 siège utilisateur + 3 invités',
						],
						[
							'Format de stockage',
							'Fichiers Markdown (.md) dans un dossier ; cache SQLite externe jetable',
							'SQLite embarqué + blobs binaires CRDT ; export manuel des pages en .md et grilles en .csv',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe et diffs Git propres ; notes inchangées identiques octet pour octet',
							'Pas d’édition directe en .md ; sauvegardes via instantanés locaux ou archives zip',
						],
						[
							'Chiffrement et synchro',
							'Chiffrement E2EE zéro-connaissance par défaut en hébergé et en auto-hébergé',
							'Synchro cloud ou auto-hébergée standard sans chiffrement E2EE zéro-connaissance par défaut',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité ; E2EE hébergée 0 $ (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus ; 0 $ auto-hébergé',
							'Cloud Free 0 $ (2 membres, 5 Go, ~10 réponses IA) ; Pro 10–12 $/membre/mois an (~16 $ mois) ; AI Max ~8 $/utilisateur/mois ; Vault ~6 $/utilisateur/mois an',
						],
						[
							'IA locale et agents',
							'Ollama, BYOK, ChatGPT Plus/Pro et Orbs durables gratuits (mémoire Markdown, horaires/événements, Grants, règle de deux)',
							'Option Vault Workspace (~6 $/utilisateur/mois an) pour Ollama/LM Studio ; AI Max (~8 $/utilisateur/mois) pour l’IA hébergée',
						],
						[
							'Prise en charge MCP',
							'noura mcp local intégré sur les services Rust partagés + accès direct sur disque',
							'Serveurs MCP communautaires et conteneurisés',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm intégrées : Tâches, Projets (Tableau, Liste, Fichiers), Calendrier (mois, semaine, jour)',
							'Bases de données en grille façon Notion, tableaux Kanban, graphiques et vues calendrier',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées vers Markdown',
							'Aucune fonction intégrée',
						],
						[
							'Extensibilité',
							'Extensions WebAssembly isolées (SDK Rust ou TypeScript) activables par dossier',
							'Pas de plateforme d’extensions Wasm isolées ; personnalisation via le code Flutter/Rust',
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
					'Choisissez AppFlowy si votre quotidien repose sur des bases de données relationnelles en grille façon Notion, des graphiques intégrés et des tableaux multi-vues, ou si vous avez besoin d’iOS, d’Android et du Web dès maintenant.',
					'Choisissez Noura si vous voulez des fichiers Markdown ordinaires sur disque compatibles avec Git et vos éditeurs habituels, une application et un serveur sous licence MIT sans paywall par siège, un chiffrement de bout en bout zéro-connaissance par défaut, Ollama et les agents Orbs gratuits sans option Vault à 6 $/mois, la dictée et la transcription de réunions hors ligne et des extensions WebAssembly isolées.',
					'Pour tester Noura à partir de votre espace AppFlowy actuel, exportez vos documents en Markdown (et vos grilles en CSV) dans un dossier sur disque, ouvrez ce dossier directement dans Noura sur macOS, Windows ou Linux, puis activez les extensions voulues dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'AppFlowy a archivé son serveur open source d’origine au profit d’AppFlowy-SelfHost-Commercial, limité gratuitement à 1 siège utilisateur et 3 invités ; Noura publie son client Rust et son serveur E2EE sous licence MIT intégrale sans plafond de sièges.',
			'AppFlowy stocke les données dans SQLite et des blobs CRDT et facture environ 6 $/utilisateur/mois en annuel pour l’option d’IA locale Vault Workspace ; Noura utilise des fichiers Markdown ordinaires et inclut Ollama, BYOK, MCP local et les Orbs gratuitement.',
			'Noura ajoute la dictée et la transcription hors ligne, des extensions WebAssembly isolées et la synchro E2EE par défaut, tandis qu’AppFlowy garde l’avantage aujourd’hui sur les bases relationnelles façon Notion et sur iOS, Android et le Web.',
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
					'Peut-on auto-héberger AppFlowy gratuitement pour une petite équipe ?',
				answer:
					'Non. AppFlowy a archivé son dépôt AppFlowy-Cloud d’origine pour le remplacer par AppFlowy-SelfHost-Commercial sous licence commerciale, qui limite strictement l’auto-hébergement gratuit à 1 siège utilisateur plus jusqu’à 3 invités. Le serveur de synchro MIT de Noura n’a aucun plafond de sièges et tourne sur SQLite ou PostgreSQL gratuitement.',
			},
			{
				question:
					'AppFlowy stocke-t-il des fichiers Markdown ordinaires sur disque comme Noura ?',
				answer:
					'Non. AppFlowy enregistre les espaces dans des bases SQLite embarquées et des blobs CRDT au sein de son dossier de données. Vous pouvez exporter les pages en Markdown et les grilles en CSV, alors que Noura lit et écrit directement des fichiers .md ordinaires dans votre dossier sans export.',
			},
			{
				question:
					'Faut-il une option payante pour utiliser des modèles locaux Ollama dans Noura ?',
				answer:
					'Non. Alors qu’AppFlowy place la prise en charge locale d’Ollama et LM Studio dans l’option payante Vault Workspace (~6 $/utilisateur/mois en annuel), Noura inclut gratuitement Ollama en local, vos clés API (BYOK), la connexion ChatGPT Plus/Pro, noura mcp en local et les agents durables Orbs dans son application MIT.',
			},
			{
				question:
					'Comment le chiffrement de synchronisation se compare-t-il entre Noura et AppFlowy ?',
				answer:
					'Noura chiffre par défaut tout le contenu synchronisé et les pièces jointes sur votre appareil avant l’envoi, si bien que les serveurs hébergés comme auto-hébergés ne voient que des données chiffrées. La synchronisation standard d’AppFlowy ne propose pas de chiffrement de bout en bout zéro-connaissance par défaut.',
			},
			{
				question:
					'Puis-je transférer mes notes AppFlowy vers Noura, et qu’en est-il du mobile ?',
				answer:
					'Oui. Exportez vos pages AppFlowy en Markdown (et vos grilles en CSV) dans un dossier local, puis ouvrez ce dossier directement dans Noura sur macOS, Windows ou Linux. Notez toutefois qu’AppFlowy propose déjà des clients iOS, Android et Web, tandis que les applications mobiles de Noura sont encore sur la feuille de route.',
			},
		],
	},
	es: {
		slug: 'noura-vs-appflowy',
		title:
			'Noura vs. AppFlowy: Markdown plano, sincronización MIT sin topes e IA local gratis',
		metaTitle: 'Noura vs. AppFlowy: Markdown, sincronización MIT e IA local | Noura',
		description:
			'Compara Noura y AppFlowy: Markdown plano frente a blobs SQLite, licencia MIT frente al autoalojamiento comercial de 1 puesto, E2EE, Ollama y Orbs gratis, y precios 2026.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'AppFlowy combina un núcleo en Rust con una interfaz Flutter para replicar documentos, tableros Kanban, bases de datos en cuadrícula y calendarios de Notion en escritorio, móvil y Web. Noura cambia las bases internas por archivos Markdown comunes en disco, app de escritorio y servidor de sincronización ambos bajo licencia MIT sin muros por puesto, cifrado de extremo a extremo de conocimiento cero, transcripción sin conexión y agentes Ollama y Orbs gratuitos.',
		heroVisual: {
			src: '/blog/noura-vs-appflowy.webp',
			alt: 'Gráfico comparativo de Noura y AppFlowy con los íconos de ambas aplicaciones lado a lado',
			caption:
				'AppFlowy lleva bases de datos y documentos estilo Notion a Flutter y SQLite con un servidor autoalojado comercial. Noura guarda todo tu espacio como archivos Markdown planos bajo licencia MIT.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'appflowy-strengths-and-storage',
				heading: 'Las bases estilo Notion de AppFlowy frente a cómo viven tus archivos en disco',
				paragraphs: [
					'AppFlowy es una de las alternativas open-core más parecidas al diseño diario de Notion. Construido con backend en Rust e interfaz en Flutter, ofrece documentos anidados, bases de datos en cuadrícula, tableros Kanban, gráficos y calendarios en macOS, Windows, Linux, iOS, Android y Web, junto con respaldos locales rotativos cuando trabajas sin conexión.',
					'AppFlowy también admite modelos locales mediante su complemento Vault Workspace para Ollama y LM Studio, y permite conectar herramientas externas a través de servidores MCP comunitarios o en contenedores.',
					'Donde AppFlowy se aparta de un espacio basado en archivos planos es en el disco. AppFlowy guarda documentos y bases de datos dentro de archivos SQLite embebidos y blobs binarios CRDT en su directorio de datos. Puedes exportar páginas sueltas a Markdown y tablas a CSV, o comprimir un respaldo del espacio, pero VS Code, Neovim, Git o scripts locales no pueden operar directamente sobre archivos .md vivos.',
				],
				figure: {
					src: '/blog/apps/appflowy.webp',
					alt: 'Interfaz de escritorio de AppFlowy mostrando la barra lateral junto a un documento Release Review con gráficos de bloqueos y bloque de resumen IA',
					caption:
						'Espacio de escritorio de AppFlowy con su barra lateral junto a una página Release Review con gráficos incrustados y una columna de resumen con IA.',
					width: 1920,
					height: 1110,
				},
			},
			{
				id: 'plain-markdown-folder-and-rust-ui',
				heading: 'Archivos Markdown reales en una carpeta e interfaz nativa en Rust',
				paragraphs: [
					'Noura guarda cada nota, tarea, ficha de proyecto, entrada de calendario, transcripción de reunión y conversación de IA como un archivo .md plano dentro de una sola carpeta en tu disco. Ningún paso de exportación se interpone entre tú y tus textos: abre cualquier archivo en otro editor, versiona la carpeta en Git o respalda con rsync.',
					'Las notas sin cambios permanecen idénticas byte por byte al abrirse, verse y cerrarse, y los identificadores estables sobreviven a movimientos y cambios de nombre en Noura o Finder. Noura usa SQLite estrictamente fuera de tu carpeta de trabajo como caché desechable de búsqueda de texto completo. Borra cada index.sqlite del disco y Noura reconstruye el mismo estado exacto desde tus archivos Markdown.',
					'Ambas apps usan Rust bajo el capó, pero su interfaz difiere: AppFlowy dibuja la interfaz con Flutter, mientras que Noura combina su núcleo en Rust con egui (vía eframe) para entregar un binario de escritorio nativo y ligero en macOS, Windows y Linux.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando carpetas Markdown junto a una nota abierta en el editor nativo en Rust',
					caption:
						'Cada nota, tarea, ficha de proyecto, entrada de calendario y transcripción en Noura corresponde directamente a un archivo Markdown común en tu disco.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'license-split-and-self-hosting-seats',
				heading: 'El servidor comercial de 1 puesto de AppFlowy frente al servidor MIT E2EE de Noura',
				paragraphs: [
					'La licencia marca la brecha más pronunciada entre ambos proyectos en 2026. El cliente de AppFlowy tiene licencia AGPL-3.0, pero su repositorio abierto original AppFlowy-Cloud fue archivado y reemplazado por AppFlowy-SelfHost-Commercial bajo licencia comercial. El autoalojamiento gratuito en ese servidor se limita estrictamente a 1 puesto de usuario (más hasta 3 invitados), así que incluso una pareja o un equipo de dos personas topa con un pago comercial en su propio servidor.',
					'Noura mantiene tanto la app de escritorio como el servidor oficial de sincronización bajo licencia MIT, sin pagos por puesto. Corre sync-server en un VPS de $5 con una sola base SQLite embebida para uso personal o equipos pequeños, o conéctalo a PostgreSQL y almacenamiento S3 cuando necesites escalar a varios nodos.',
					'El cifrado viene integrado desde el inicio. Noura cifra tus archivos y adjuntos en tu dispositivo antes de subirlos, de modo que tanto los planes alojados como los servidores autoalojados solo almacenan texto cifrado. La sincronización estándar de AppFlowy Cloud se basa en seguridad de transporte y almacenamiento en servidor, no en cifrado de extremo a extremo de conocimiento cero.',
				],
			},
			{
				id: 'plugins-calendar-and-offline-transcription',
				heading:
					'Plugins WebAssembly aislados, Calendario integrado y transcripción sin conexión',
				paragraphs: [
					'AppFlowy resuelve bien cuadrículas estructuradas, tableros Kanban y vistas de calendario, pero no incluye dictado por voz sin conexión ni transcripción de reuniones, ni un entorno aislado de plugins WebAssembly.',
					'Noura usa un núcleo nativo compacto en Rust para archivos, búsqueda, editor Markdown visual y motor de voz local. Todo flujo más allá de las notas se entrega como plugin WebAssembly opcional y reemplazable en Wasmtime, bajo el mismo límite de permisos disponible para plugins de terceros en Rust y TypeScript. Activa lo que necesite cada carpeta en Configuración > Plugins:',
				],
				bullets: [
					'Calendario muestra cuadrículas de mes, semana y día junto a tareas con fecha sin conectores externos.',
					'Tareas ofrece vistas de Hoy, Próximos 7 días, Todas y Mis listas con vencimientos, prioridades y enlaces directos a tus notas.',
					'Proyectos organiza el trabajo en varios pasos en vistas de Tablero, Lista y Archivos sobre la misma carpeta Markdown.',
					'Dictado y Transcripción de reuniones capturan el micrófono o el audio del sistema sin conexión en tu equipo y guardan transcripciones limpias en Markdown directo en tu carpeta, sin subir nada a la nube.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Plugin nativo de Calendario de Noura mostrando una cuadrícula completa de agenda respaldada por archivos Markdown del espacio',
					caption:
						'Noura Calendario funciona como un plugin WebAssembly oficial con vistas nativas de agenda guardadas como archivos comunes en tu carpeta.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'free-local-ai-and-orbs-vs-vault-addon',
				heading: 'Ollama y agentes Orbs gratis frente a Vault Workspace y AI Max de pago',
				paragraphs: [
					'AppFlowy divide el acceso a la IA en complementos de pago. Cloud Free incluye unas 10 respuestas de IA. La IA alojada ilimitada exige el complemento AI Max por unos $8/usuario/mes, y desbloquear modelos locales de Ollama o LM Studio con el complemento Vault Workspace cuesta unos $6/usuario/mes facturado anual. La integración MCP externa también depende de servidores comunitarios o en contenedores en vez de un binario local integrado.',
					'El trabajo diario con IA en 2026 ya fue más allá de pedir a un asistente que resuma una página. La gente busca agentes persistentes con memoria propia que se ejecuten por horarios o eventos. Hoy muchos equipos sienten que deben elegir entre mantener un demonio local casero como OpenClaw o entregar archivos y credenciales a máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus. Cuando Manus tuvo que borrar meses de datos durante el cierre de su adquisición por Meta en 2026, quedó claro lo frágil que resulta dejar la memoria de tus agentes en la máquina virtual de un proveedor.',
					'Noura incluye gratis en la app MIT modelos locales de Ollama, claves API propias (BYOK), inicio de sesión de ChatGPT Plus/Pro, un servidor local noura mcp integrado y agentes persistentes Orbs. Un Orb es un archivo Markdown común con instrucciones, guarda su memoria persistente en Markdown junto a tus notas y corre bajo demanda, según horario o cuando ocurre un evento en la carpeta (como terminar una transcripción de reunión).',
					'El motor en Rust aplica directamente los límites de permisos. Cada Orb opera bajo Grants firmados por dispositivo que restringen carpetas, herramientas y servidores de red. Cada vez que una ejecución lee datos externos no confiables de la web, una edición compartida o una herramienta, Noura aplica la Regla de dos (Rule of Two) y pausa llamadas de red salientes antes de que texto del espacio salga de tu dispositivo.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat de IA y Orbs de Noura trabajando directamente sobre archivos Markdown locales bajo permisos explícitos',
					caption:
						'Noura incluye soporte local para Ollama, BYOK, ChatGPT Plus/Pro y agentes programados Orbs gratis en la app MIT bajo Grants firmados y controles de la Regla de dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'pricing-and-platforms-2026',
				heading: 'Precios 2026 y balance de plataformas',
				paragraphs: [
					'El plan Cloud Free de AppFlowy ofrece 2 miembros, 5 GB de almacenamiento y unas 10 respuestas de IA. AppFlowy Pro cuesta $10–$12/miembro/mes facturado anual (unos $16/mes mensual). Sumar AI Max agrega unos $8/usuario/mes, y añadir Vault Workspace para Ollama o LM Studio cuesta unos $6/usuario/mes facturado anual. Autoalojar mediante AppFlowy-SelfHost-Commercial da 1 puesto de usuario gratuito y hasta 3 invitados antes de exigir licencia comercial.',
					'La app nativa en Rust de Noura es gratuita, de código abierto MIT e ilimitada sin conexión, sin cuenta y sin recargos por usar Ollama local o claves BYOK. La sincronización cifrada alojada empieza en Free ($0, 100 MB, 1 espacio, hasta 4 miembros), seguida de Standard ($4/mes anual o $5/mes mensual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual o $10/mes mensual, 10 GB, 10 espacios, hasta 20 miembros). Autoalojar el servidor MIT oficial no tiene costos de licencia ni topes de puestos.',
					'En alcance de plataformas, AppFlowy cubre más terreno hoy: macOS, Windows, Linux, Web, iOS y Android. Noura ofrece compilaciones nativas de escritorio para macOS, Windows y Linux hoy, con los clientes de iOS y Android en la hoja de ruta.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa lado a lado: Noura vs. AppFlowy',
				paragraphs: [
					'Ambas aplicaciones usan Rust para ofrecer rapidez local y buscan reemplazar espacios SaaS cerrados. Divergen con fuerza en archivos Markdown planos, licencias de autoalojamiento, cifrado de conocimiento cero e IA local gratis frente a de pago.',
				],
				table: {
					headers: ['Criterio', 'Noura', 'AppFlowy'],
					rows: [
						[
							'Licencia y código',
							'Código abierto MIT sin divisiones (app de escritorio y servidor de sincronización)',
							'Open-core dividido: cliente AGPL-3.0; AppFlowy-Cloud archivado y reemplazado por AppFlowy-SelfHost-Commercial',
						],
						[
							'Autoalojamiento y puestos',
							'Servidor MIT (SQLite o PostgreSQL + S3); cero límites de puestos',
							'AppFlowy-SelfHost-Commercial; nivel gratuito limitado estrictamente a 1 puesto + 3 invitados',
						],
						[
							'Formato de almacenamiento',
							'Archivos Markdown (.md) en una carpeta; caché SQLite externa desechable',
							'SQLite embebido + blobs binarios CRDT; exportación manual de páginas a .md y cuadrículas a .csv',
						],
						[
							'Editores externos y Git',
							'Edición directa en vivo y diffs limpios en Git; notas sin cambios idénticas byte por byte',
							'Sin edición en vivo de carpetas .md; respaldos mediante instantáneas locales o archivos zip',
						],
						[
							'Cifrado y sincronización',
							'Cifrado E2EE de conocimiento cero por defecto en sincronización alojada y autoalojada',
							'Sincronización estándar en la nube o autoalojada sin E2EE de conocimiento cero por defecto',
						],
						[
							'Precios en 2026',
							'Escritorio gratuito ilimitado; E2EE alojado $0 (100 MB), $4/mes anual Standard, $8/mes anual Plus; $0 autoalojado',
							'Cloud Free $0 (2 miembros, 5 GB, ~10 respuestas IA); Pro $10–$12/miembro/mes anual (~$16 mes); AI Max ~$8/usuario/mes; Vault ~$6/usuario/mes anual',
						],
						[
							'IA local y agentes',
							'Ollama, BYOK, ChatGPT Plus/Pro y agentes persistentes Orbs gratis (memoria Markdown, horarios/eventos, Grants, Regla de dos)',
							'Complemento Vault Workspace (~$6/usuario/mes anual) para Ollama/LM Studio; AI Max (~$8/usuario/mes) para IA alojada',
						],
						[
							'Soporte MCP',
							'noura mcp local integrado sobre servicios Rust compartidos + acceso directo en disco',
							'Servidores MCP comunitarios y en contenedores',
						],
						[
							'Tareas, Proyectos y Calendario',
							'Plugins Wasm integrados: Tareas, Proyectos (Tablero, Lista, Archivos), Calendario (mes, semana, día)',
							'Bases de datos en cuadrícula estilo Notion, tableros Kanban, gráficos y vistas de calendario',
						],
						[
							'Voz y transcripción',
							'Dictado y Transcripción de reuniones sin conexión directo a Markdown',
							'Sin función integrada',
						],
						[
							'Extensibilidad',
							'Plugins WebAssembly aislados (SDK en Rust o TypeScript) activables por carpeta',
							'Sin plataforma aislada de plugins Wasm; requiere bifurcar o modificar el código Flutter/Rust',
						],
						[
							'Plataformas',
							'macOS, Windows y Linux nativos (iOS y Android en la hoja de ruta)',
							'macOS, Windows, Linux, Web, iOS y Android',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Qué espacio encaja con tu forma de trabajar',
				paragraphs: [
					'Elige AppFlowy si dependes a diario de bases de datos relacionales en cuadrícula estilo Notion, gráficos incrustados y tablas con múltiples vistas, o si necesitas acceso en iOS, Android y Web hoy mismo.',
					'Elige Noura si quieres archivos Markdown comunes en disco compatibles con Git y editores externos, app de escritorio y servidor bajo licencia MIT sin pagos por puesto, cifrado de extremo a extremo de conocimiento cero por defecto, Ollama local y agentes persistentes Orbs gratis sin pagar el complemento Vault de $6/mes, dictado y transcripción de reuniones sin conexión integrados y plugins WebAssembly aislados.',
					'Para probar Noura con tu espacio actual de AppFlowy, exporta tus documentos a Markdown (y tus tablas a CSV) en una carpeta del disco, ábrela en Noura en macOS, Windows o Linux y activa los plugins que quieras en Configuración > Plugins.',
				],
			},
		],
		takeaways: [
			'AppFlowy archivó su nube open source original a favor de AppFlowy-SelfHost-Commercial, que limita el autoalojamiento gratuito a 1 puesto de usuario y 3 invitados; Noura publica su app en Rust y servidor E2EE bajo MIT sin divisiones ni límites de puestos.',
			'AppFlowy guarda los datos dentro de SQLite embebido y blobs CRDT y cobra unos $6/usuario/mes anual por su complemento de IA local Vault Workspace; Noura usa archivos Markdown planos en disco e incluye Ollama, BYOK, MCP local y agentes Orbs gratis.',
			'Noura añade Dictado y Transcripción sin conexión, plugins Wasm aislados y sincronización E2EE de conocimiento cero, mientras AppFlowy lleva ventaja hoy en bases relacionales estilo Notion y cobertura en iOS, Android y Web.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Notion',
				href: '/es/blog/noura-vs-notion/',
			},
			{
				label: 'Autoaloja sincronización Markdown cifrada',
				href: '/es/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Por qué SQLite es una caché desechable en Noura',
				href: '/es/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Mejores alternativas a Notion',
				href: '/es/blog/best-notion-alternatives/',
			},
		],
		faqs: [
			{
				question: '¿Puedo autoalojar AppFlowy gratis para un equipo pequeño?',
				answer:
					'No. AppFlowy archivó el repositorio original AppFlowy-Cloud y lo sustituyó por AppFlowy-SelfHost-Commercial bajo licencia comercial, limitando el autoalojamiento gratuito a 1 puesto de usuario más hasta 3 invitados. El servidor MIT de Noura no tiene límites de puestos y corre en SQLite o PostgreSQL sin costo de licencia.',
			},
			{
				question: '¿AppFlowy guarda archivos Markdown planos en el disco como Noura?',
				answer:
					'No. AppFlowy almacena los espacios en bases SQLite embebidas y blobs CRDT dentro de su directorio de datos. Puedes exportar páginas a Markdown y bases de datos a CSV, mientras que Noura lee y escribe archivos .md comunes directo en tu carpeta sin exportar.',
			},
			{
				question: '¿Necesito un complemento de pago para usar modelos locales de Ollama en Noura?',
				answer:
					'No. Mientras AppFlowy exige el complemento de pago Vault Workspace (~$6/usuario/mes anual) para usar Ollama o LM Studio en local, Noura incluye modelos locales de Ollama, claves BYOK, ChatGPT Plus/Pro, noura mcp local y agentes persistentes Orbs gratis en la app MIT.',
			},
			{
				question: '¿Cómo se compara el cifrado de sincronización entre Noura y AppFlowy?',
				answer:
					'Noura cifra todo el contenido sincronizado y sus adjuntos en tu dispositivo antes de subirlos por defecto, de modo que tanto los servidores alojados como autoalojados solo guardan texto cifrado. La sincronización estándar de AppFlowy no ofrece cifrado de extremo a extremo de conocimiento cero por defecto.',
			},
			{
				question: '¿Puedo mover mis notas de AppFlowy a Noura, y qué pasa con las apps móviles?',
				answer:
					'Sí. Exporta tus páginas de AppFlowy a Markdown (y tus bases a CSV) en una carpeta local y ábrela directamente en Noura en macOS, Windows o Linux. Ten en cuenta que AppFlowy ya tiene clientes de iOS, Android y Web, mientras que las apps móviles de Noura siguen en la hoja de ruta.',
			},
		],
	},
};
