import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-standard-notes',
		title:
			'Noura vs. Standard Notes: Free Markdown, Plain Files, and Native Rust Beyond $90/yr Paywalls',
		metaTitle: 'Noura vs. Standard Notes: Free Markdown, E2EE & MIT | Noura',
		description:
			'Compare Noura and Standard Notes on paywalled Markdown ($90/yr) vs. free plain .md files, Proton backing, MIT vs. AGPL, offline transcription, and Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Standard Notes built a decade-long reputation for audited zero-knowledge encryption, open-source code, and Proton backing since April 2024. The catch is a steep paywall: the free plan allows plain text only, locking Markdown, folders, and checklists behind a $90/yr subscription. Noura pairs end-to-end encrypted sync and MIT open-source code with plain .md files on disk, free Markdown, Tasks, Projects, Calendar, offline transcription, and optional Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-standard-notes.webp',
			alt: 'Noura vs. Standard Notes comparison graphic showing the Noura and Standard Notes app icons side by side',
			caption:
				'Standard Notes locks notes inside an encrypted database with Markdown and folders behind paid plans. Noura puts plain Markdown notes, tasks, projects, calendar items, transcripts, and optional Orbs in one local folder.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'standard-notes-strengths',
				heading: 'Where Standard Notes earned its reputation',
				paragraphs: [
					'Standard Notes has one of the strongest security track records in personal note-taking. Every note, tag, and attachment is encrypted client-side before sync, backed by independent security audits and an open-source codebase (AGPL-3.0 for the client and GPL-3.0 for the server). Proton acquired Standard Notes in April 2024, giving the project long-term organizational backing from a company known for encrypted mail, drive, and VPN services.',
					'Standard Notes also delivers solid cross-platform reach and account hardening. Even the free plan supports unlimited devices across macOS, Windows, Linux, iOS, Android, and Web. Paid tiers add 2FA with YubiKey hardware security keys, a built-in 2FA token authenticator, and up to 100 GB of encrypted cloud storage on the Professional tier.',
					'Where frustration builds for everyday users is the cost of basic writing tools and the pace of product development. Standard Notes has remained separate from Proton Unlimited subscriptions through 2026, and many longtime users feel the desktop client has drifted into maintenance mode while Proton puts its primary editor engineering into Proton Docs.',
				],
				figure: {
					src: '/blog/apps/standard-notes.webp',
					alt: 'Standard Notes three-pane desktop interface showing Views and nested Tags on the left, searchable pinned notes with a task progress bar in the middle, and a Markdown toolbar editor on the right',
					caption:
						'Standard Notes three-pane desktop interface with nested tags on the left, pinned notes in the center, and a paid Markdown editor on the right.',
					width: 1074,
					height: 516,
				},
			},
			{
				id: 'markdown-paywall-vs-free-core',
				heading: 'A $90/yr paywall for Markdown and folders vs. free core tools',
				paragraphs: [
					'Standard Notes uses annual-first pricing with a narrow free tier. Standard Free ($0) gives you plain text notes only. Markdown editing, the Super rich-text editor, spreadsheets, checklists, nested folders, code editors, file attachments, and the Web Clipper are all paywalled.',
					'Unlocking Markdown, Super and spreadsheet editors, checklists, folders, and 1 year of note history requires the Productivity plan at $90/yr. Moving up to Professional at $120/yr adds 100 GB of encrypted storage, unlimited version history, and hardware security keys. As of 2026, none of these plans are bundled into Proton Unlimited, so Proton subscribers still pay a separate bill.',
					'Noura starts from the opposite baseline. The native Rust desktop app is MIT open source, free, and unlimited offline with no account required. WYSIWYG Markdown editing, folders, checklists, Tasks, Projects, Calendar, and offline Dictation and Meeting Transcription are free core capabilities, never locked behind an annual subscription. You only pay if you choose Noura’s hosted end-to-end encrypted sync beyond the Free tier ($0 for 100 MB, 1 workspace, up to 4 members): Standard is $4/mo billed yearly ($48/yr) or $5 monthly for 1 GB, and Plus is $8/mo yearly ($96/yr) or $10 monthly for 10 GB. Self-hosting the official MIT sync server on SQLite or PostgreSQL costs $0 in license fees.',
				],
			},
			{
				id: 'plain-markdown-vs-json-backups',
				heading: 'Plain .md files on disk vs. an encrypted database and JSON exports',
				paragraphs: [
					'Standard Notes stores your notes in an encrypted database synced to its servers (or a self-hosted instance). Its official backup and export format is JSON, either encrypted or decrypted, rather than a live directory of Markdown files. If you want to edit notes in VS Code or Neovim, track revisions in Git, or read a folder with standard command-line tools, you have to run exports and convert JSON records into .md files yourself.',
					'Noura keeps every note, task, project brief, calendar entry, meeting transcript, and optional AI conversation as an ordinary .md file inside a single folder on your computer. Any external editor, Git repository, rsync backup, or local coding agent can work directly on those files without an export step. Unchanged notes stay byte-for-byte identical across open and close, and stable object IDs survive moves and renames inside Noura or your file manager.',
					'Noura uses SQLite only for fast full-text search, stored strictly outside your workspace folder as a disposable cache. Delete every index.sqlite file on disk and Noura rebuilds the exact same state from your plain Markdown files. When you turn sync on, Noura wraps keys with X-Wing (ML-KEM-768 + X25519) HPKE and encrypts every synced byte with XChaCha20-Poly1305 on your device before upload, keeping keys in your operating system’s credential store.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every note, task, project brief, calendar entry, and transcript in Noura lives as an ordinary .md file inside one folder you control.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'native-rust-and-built-in-workflows',
				heading:
					'Native Rust speed, Calendar, Tasks, Projects, and offline transcription',
				paragraphs: [
					'Standard Notes’ desktop client wraps a web interface in Electron, and its paid extensions focus on document editors (Markdown, Super, spreadsheets, code) plus a 2FA authenticator. It has no native project boards, no calendar view, and no audio dictation or meeting transcription.',
					'Noura is written natively in Rust with egui (via eframe) for macOS, Windows, and Linux. Startup is fast, memory footprint stays low, and every workflow beyond files, search, and the Markdown editor ships as an optional WebAssembly plugin running inside Wasmtime on the same capability boundary used by third-party Rust and TypeScript plugins. Toggle what you want per folder in Settings > Plugins:',
				],
				bullets: [
					'Calendar renders month, week, and day grids directly alongside dated workspace tasks.',
					'Tasks gives you Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links to notes.',
					'Projects organizes multi-step work across Board, List, and Files views backed by the same Markdown folder.',
					'Dictation and Meeting Transcription capture microphone or system audio completely offline on your computer and write clean Markdown transcripts into your folder with zero cloud upload.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura native Calendar plugin showing a desktop schedule grid alongside workspace files in the Rust app',
					caption:
						'Noura Calendar runs as a free first-party WebAssembly plugin, keeping schedule items as plain Markdown files in your folder.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'optional-orbs-and-local-mcp',
				heading: 'Privacy-preserving Orbs agents and local MCP (or zero AI)',
				paragraphs: [
					'Standard Notes has no AI features and no MCP integration. For users who refuse cloud AI on private notes, that avoids unwanted data sharing. Yet anyone who wants local automation, meeting summaries, or coding-agent access to their notes is left with no clean bridge.',
					'Noura keeps that choice strictly under your control. Leave the AI plugin turned off for a folder and Noura makes zero AI calls anywhere. Turn it on for workspaces where automation helps, and plaintext authorization still stays on your own device: use fully offline local Ollama models, your own API keys (BYOK), or ChatGPT Plus/Pro sign-in.',
					'Noura’s long-running agents, called Orbs, are plain Markdown files with instructions and persistent Markdown memory stored right beside your notes. An Orb can run on demand, on a schedule, or on a workspace event (for example, right after an offline meeting transcript finishes). Noura enforces security boundaries in the Rust runtime rather than trusting a prompt: signed per-device Grants cap which folders, tools, and network hosts an Orb may touch, and the Rule of Two pauses outbound network calls whenever a run reads untrusted external input. External coding agents can also connect through local noura mcp over the same Rust services.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface operating directly on local Markdown files under explicit permission grants',
					caption:
						'Noura’s optional AI plugin and Orbs run locally with Ollama or BYOK, storing persistent Markdown memory under signed Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. Standard Notes',
				paragraphs: [
					'Both apps are open source and treat zero-knowledge encryption as a non-negotiable baseline. They differ sharply on what is free, how files sit on disk, desktop architecture, and workflow depth.',
				],
				table: {
					headers: ['Capability', 'Noura', 'Standard Notes'],
					rows: [
						[
							'License & governance',
							'MIT open source (desktop app and sync server)',
							'AGPL-3.0 (client) and GPL-3.0 (server); acquired by Proton (April 2024)',
						],
						[
							'Free tier capabilities',
							'Full Markdown, folders, checklists, Tasks, Projects, Calendar, offline transcription, unlimited offline',
							'Plain text notes only; unlimited devices and sync (Markdown, folders, checklists paywalled)',
						],
						[
							'2026 pricing',
							'Free desktop; hosted E2EE $0 Free (100 MB), $4/mo yr ($48/yr) Standard (1 GB), $8/mo yr ($96/yr) Plus (10 GB); $0 self-host',
							'Free $0 (plain text only); Productivity $90/yr (Markdown, folders, checklists); Professional $120/yr (100 GB, YubiKey); not in Proton Unlimited',
						],
						[
							'Storage & export format',
							'Plain Markdown (.md) files in one folder; disposable external SQLite cache',
							'Encrypted database; official export is JSON (decrypted or encrypted)',
						],
						[
							'External editors & Git',
							'Full live editing and clean Git diffs; byte-for-byte preservation',
							'No live .md folder editing; requires JSON export and conversion',
						],
						[
							'Security & encryption',
							'E2EE sync (X-Wing HPKE + XChaCha20-Poly1305); OS credential store; open MIT code',
							'Audited zero-knowledge E2EE; 2FA + YubiKey hardware keys (Pro); built-in 2FA authenticator',
						],
						[
							'Self-hosted sync',
							'Official MIT Rust server on single SQLite file or PostgreSQL + S3',
							'Official GPL-3.0 self-hosted server (Docker stack)',
						],
						[
							'Tasks, Projects & Calendar',
							'Free built-in Wasm plugins: Tasks, Projects (Board, List, Files), Calendar',
							'Checklists on Productivity+; no Projects boards or Calendar',
						],
						[
							'Voice & Transcription',
							'Built-in 100% offline Dictation & Meeting Transcription into Markdown',
							'None built in',
						],
						[
							'AI & MCP',
							'Optional per folder: local Ollama, BYOK, ChatGPT Plus/Pro, Orbs (Grants + Rule of Two), local noura mcp',
							'None (no AI features or MCP)',
						],
						[
							'Desktop UI & platforms',
							'Native Rust + egui on macOS, Windows, and Linux (iOS & Android on roadmap)',
							'Electron / Web desktop + iOS, Android, and Web',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which encrypted workspace fits how you work',
				paragraphs: [
					'Stay with Standard Notes if you rely on iOS, Android, and Web apps today, want Proton-backed encrypted storage up to 100 GB, use YubiKey hardware keys and the built-in 2FA authenticator, or specifically want a long-audited encrypted vault for plain text and spreadsheets.',
					'Choose Noura if you refuse to pay $90/yr just to unlock Markdown, folders, and checklists, want ordinary .md files on disk that work directly with Git and external editors, prefer a fast native Rust desktop app on macOS, Windows, and Linux with MIT self-hosting on SQLite or PostgreSQL, and want built-in Tasks, Projects, Calendar, offline meeting transcription, and optional Orbs agents under local permission rules.',
					'To move notes from Standard Notes into Noura, export a decrypted backup from Standard Notes, convert the exported note entries into plain .md files (or export individual notes to Markdown), and open that folder directly in Noura.',
				],
			},
		],
		takeaways: [
			'Standard Notes restricts its free tier to plain text only and charges $90/yr (Productivity) to unlock Markdown, folders, and checklists (still not bundled in Proton Unlimited in 2026); Noura includes Markdown, folders, checklists, Tasks, Projects, Calendar, and offline transcription free under the MIT license.',
			'Standard Notes stores notes in an encrypted database with JSON-only official exports; Noura keeps plain .md files in one folder on disk with a disposable SQLite search cache and E2EE sync.',
			'Standard Notes leads on mature mobile/web apps, 100 GB encrypted storage, and YubiKey/authenticator support, whereas Noura delivers native Rust desktop speed, simple MIT SQLite/PostgreSQL self-hosting, offline transcription, local MCP, and optional Orbs.',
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
				label: 'Self-host encrypted Markdown sync',
				href: '/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Free offline meeting transcription',
				href: '/blog/free-offline-meeting-transcription-macos-windows-linux/',
			},
		],
		faqs: [
			{
				question: 'Is Markdown free in Standard Notes in 2026?',
				answer:
					'No. Standard Notes’ free plan supports plain text notes only. Unlocking Markdown editors, the Super rich-text editor, checklists, folders, spreadsheets, attachments, and the Web Clipper requires the Productivity plan ($90/yr) or Professional ($120/yr). In Noura, Markdown, folders, checklists, Tasks, Projects, and Calendar are free.',
			},
			{
				question: 'Is Standard Notes included in Proton Unlimited in 2026?',
				answer:
					'No. Although Proton acquired Standard Notes in April 2024, Standard Notes remains billed separately in 2026 ($90/yr for Productivity, $120/yr for Professional) and is not bundled into Proton Unlimited.',
			},
			{
				question: 'How does Noura’s file storage differ from Standard Notes?',
				answer:
					'Standard Notes stores notes inside an encrypted database and exports backups as JSON files. Noura stores every note, task, project brief, calendar entry, and transcript as ordinary .md files in a single folder on disk, so Git, VS Code, Neovim, and local tools can read and edit them directly.',
			},
			{
				question: 'Does Noura match Standard Notes on end-to-end encryption?',
				answer:
					'Noura encrypts all synced workspace content and attachments on your device using X-Wing (ML-KEM-768 + X25519) HPKE and XChaCha20-Poly1305 before upload, so neither hosted servers nor a self-hosted MIT sync-server can read your notes. Standard Notes adds a longer history of independent third-party audits, YubiKey hardware keys, and an app-managed encrypted local store.',
			},
			{
				question: 'Can I turn off AI completely in Noura if I am migrating from Standard Notes?',
				answer:
					'Yes. Noura’s AI plugin is optional and toggled per folder in Settings > Plugins. Leave it disabled for a completely zero-AI encrypted Markdown workspace, or pair it with local Ollama models so no text ever leaves your machine.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-standard-notes',
		title:
			'Noura vs Standard Notes : Markdown gratuit, fichiers ouverts et Rust natif sans mur à 90 $/an',
		metaTitle: 'Noura vs Standard Notes : Markdown gratuit, E2EE et MIT | Noura',
		description:
			'Comparez Noura et Standard Notes : Markdown payant (90 $/an) contre fichiers .md gratuits, rachat par Proton, MIT vs AGPL, transcription hors ligne et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Standard Notes s’est forgé en dix ans une solide réputation grâce à son chiffrement zéro-connaissance audité, son code libre et l’appui de Proton depuis avril 2024. Le revers tient à son mur payant : le forfait gratuit se limite au texte brut, réservant le Markdown, les dossiers et les listes à cocher à un abonnement de 90 $/an. Noura associe synchronisation chiffrée de bout en bout et licence MIT à de vrais fichiers .md sur disque, avec Markdown, Tâches, Projets, Calendrier, transcription hors ligne et agents Orbs optionnels.',
		heroVisual: {
			src: '/blog/noura-vs-standard-notes.webp',
			alt: 'Visuel comparatif Noura et Standard Notes présentant les icônes des deux applications côte à côte',
			caption:
				'Standard Notes range vos notes dans une base chiffrée avec Markdown et dossiers réservés aux forfaits payants. Noura réunit notes Markdown, tâches, projets, calendrier, transcriptions et Orbs optionnels dans un seul dossier local.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'standard-notes-strengths',
				heading: 'Ce qui fait la force de Standard Notes',
				paragraphs: [
					'Standard Notes possède l’un des bilans de sécurité les plus éprouvés du marché des notes personnelles. Chaque note, étiquette et pièce jointe est chiffrée côté client avant synchronisation, avec des audits indépendants et un code source ouvert (AGPL-3.0 pour le client et GPL-3.0 pour le serveur). Proton a racheté Standard Notes en avril 2024, apportant un adossement durable auprès d’un acteur reconnu pour le courriel, le stockage et le VPN chiffrés.',
					'Standard Notes assure aussi une large couverture de plateformes et une sécurité de compte poussée. Même l’offre gratuite accepte un nombre illimité d’appareils sur macOS, Windows, Linux, iOS, Android et le Web. Les offres payantes ajoutent l’authentification 2FA avec clés matérielles YubiKey, un gestionnaire de codes 2FA intégré et jusqu’à 100 Go de stockage chiffré en ligne sur le forfait Professional.',
					'La frustration vient plutôt du prix des outils d’écriture de base et du rythme d’évolution du produit. Standard Notes reste facturé à part de Proton Unlimited en 2026, et beaucoup d’utilisateurs historiques ressentent une forme de mode maintenance sur le client de bureau pendant que Proton concentre ses efforts sur Proton Docs.',
				],
				figure: {
					src: '/blog/apps/standard-notes.webp',
					alt: 'Interface de bureau à trois volets de Standard Notes affichant Vues et étiquettes imbriquées à gauche, notes épinglées avec barre de progression de tâches au centre et éditeur Markdown à droite',
					caption:
						'Interface de bureau à trois volets de Standard Notes avec étiquettes imbriquées à gauche, notes épinglées au centre et éditeur Markdown payant à droite.',
					width: 1074,
					height: 516,
				},
			},
			{
				id: 'markdown-paywall-vs-free-core',
				heading: 'Un mur à 90 $/an pour le Markdown et les dossiers contre des outils gratuits',
				paragraphs: [
					'Standard Notes privilégie la facturation annuelle et limite fortement son forfait gratuit. Standard Free (0 $) ne permet que des notes en texte brut. L’édition Markdown, l’éditeur riche Super, les feuilles de calcul, les listes à cocher, les dossiers, les éditeurs de code, les pièces jointes et le Web Clipper sont tous payants.',
					'Pour débloquer le Markdown, les éditeurs Super et tableur, les listes à cocher, les dossiers et un an d’historique, il faut le forfait Productivity à 90 $/an. Le palier Professional à 120 $/an ajoute 100 Go de stockage chiffré, l’historique illimité et les clés matérielles de sécurité. En 2026, aucun de ces forfaits n’est inclus dans Proton Unlimited : les abonnés Proton paient toujours une seconde facture.',
					'Noura part du principe inverse. L’application de bureau native en Rust est libre sous licence MIT, gratuite et illimitée hors ligne, sans création de compte. L’éditeur Markdown visuel, les dossiers, les cases à cocher, Tâches, Projets, Calendrier, la dictée et la transcription de réunions hors ligne sont gratuits dès le départ, sans abonnement annuel. Vous ne payez que si vous choisissez la synchronisation chiffrée hébergée au-delà du forfait Gratuit (0 $ pour 100 Mo, 1 espace, jusqu’à 4 membres) : Standard revient à 4 $/mois en annuel (48 $/an) ou 5 $/mois mensuel pour 1 Go, et Plus à 8 $/mois en annuel (96 $/an) ou 10 $/mois mensuel pour 10 Go. Auto-héberger le serveur MIT officiel sur SQLite ou PostgreSQL coûte 0 $ en licence.',
				],
			},
			{
				id: 'plain-markdown-vs-json-backups',
				heading: 'Vrais fichiers .md sur disque contre base chiffrée et export JSON',
				paragraphs: [
					'Standard Notes range vos notes dans une base chiffrée synchronisée avec ses serveurs (ou votre instance auto-hébergée). Son format officiel de sauvegarde et d’export est le JSON, chiffré ou déchiffré, plutôt qu’un dossier actif de fichiers Markdown. Si vous voulez éditer vos notes dans VS Code ou Neovim, suivre l’historique dans Git ou lire un dossier en ligne de commande, il faut exporter puis convertir les entrées JSON en fichiers .md.',
					'Noura enregistre chaque note, tâche, fiche de projet, événement de calendrier, transcription de réunion et conversation IA optionnelle sous forme de fichier .md ordinaire dans un seul dossier sur votre ordinateur. N’importe quel éditeur externe, dépôt Git, sauvegarde rsync ou agent de code local travaille directement sur ces fichiers sans étape d’export. Les notes inchangées restent identiques octet pour octet à l’ouverture et à la fermeture, et des identifiants stables survivent aux déplacements et renommages dans Noura ou votre gestionnaire de fichiers.',
					'Noura n’emploie SQLite que pour la recherche plein texte rapide, strictement hors du dossier de travail comme cache jetable. Supprimez chaque fichier index.sqlite sur disque et Noura reconstruit exactement le même état à partir de vos fichiers Markdown. Quand vous activez la synchronisation, Noura enveloppe les clés avec X-Wing (ML-KEM-768 + X25519) HPKE et chiffre chaque octet avec XChaCha20-Poly1305 sur votre appareil avant l’envoi, les clés restant dans le trousseau du système.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant des dossiers Markdown ordinaires à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque note, tâche, fiche de projet, entrée de calendrier et transcription dans Noura vit comme un fichier .md ordinaire dans un dossier qui vous appartient.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'native-rust-and-built-in-workflows',
				heading:
					'Vitesse native en Rust, Calendrier, Tâches, Projets et transcription hors ligne',
				paragraphs: [
					'Le client de bureau de Standard Notes repose sur une interface web dans Electron, et ses extensions payantes se concentrent sur des éditeurs de documents (Markdown, Super, tableurs, code) ainsi qu’un outil 2FA. On n’y trouve ni tableaux de projet, ni vue calendrier, ni dictée vocale ou transcription de réunions.',
					'Noura est écrit nativement en Rust avec egui (via eframe) pour macOS, Windows et Linux. Le démarrage est rapide, la consommation de mémoire reste modérée, et chaque outil au-delà des fichiers, de la recherche et de l’éditeur Markdown fonctionne comme une extension WebAssembly optionnelle dans Wasmtime, sur la même frontière de permissions que les extensions tierces en Rust ou TypeScript. Activez ce qui sert dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Calendrier affiche des grilles mois, semaine et jour directement reliées aux tâches datées du dossier.',
					'Tâches propose les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Tout (All) et Mes listes (My lists) avec échéances, priorités et liens vers vos notes.',
					'Projets organise vos chantiers en vues Tableau (Board), Liste (List) et Fichiers (Files) adossées au même dossier Markdown.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système entièrement hors ligne sur votre ordinateur et écrivent une transcription Markdown propre dans votre dossier, sans aucun envoi vers un serveur.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Extension native Calendrier de Noura affichant une grille d’horaire à côté des fichiers de l’espace de travail dans l’application Rust',
					caption:
						'Noura Calendrier fonctionne comme une extension WebAssembly intégrée et gratuite, enregistrant vos rendez-vous en fichiers Markdown dans votre dossier.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'optional-orbs-and-local-mcp',
				heading: 'Agents Orbs respectueux de la vie privée et MCP local (ou zéro IA)',
				paragraphs: [
					'Standard Notes n’intègre ni IA ni serveur MCP. Pour ceux qui refusent toute IA infonuagique sur des notes privées, cela évite les fuites involontaires. En contrepartie, quiconque souhaite résumer des réunions localement ou laisser un outil local interroger ses notes ne dispose d’aucune passerelle directe.',
					'Noura laisse ce choix entièrement entre vos mains. Laissez l’extension IA éteinte dans un dossier et Noura n’effectue aucun appel à un modèle. Activez-la là où l’automatisation vous aide, et le contrôle sur le texte en clair reste sur votre machine : utilisez des modèles locaux Ollama entièrement hors ligne, vos propres clés API (BYOK) ou une connexion ChatGPT Plus/Pro.',
					'Les agents durables de Noura, appelés Orbs, sont des fichiers Markdown ordinaires contenant des consignes et une mémoire Markdown persistante rangée à côté de vos notes. Un Orb se lance à la demande, selon un horaire ou sur un événement du dossier (par exemple dès qu’une transcription hors ligne se termine). Noura applique les règles de sécurité dans le moteur Rust sans se fier aux promesses d’un prompt : des autorisations signées par appareil (Grants) bornent les dossiers, outils et hôtes réseau accessibles, et la règle de deux (Rule of Two) suspend tout appel réseau sortant dès qu’une exécution lit une entrée externe non fiable. Les agents de code externes se connectent aussi via noura mcp en local sur les mêmes services Rust.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface IA et Orbs de Noura travaillant directement sur les fichiers Markdown locaux sous contrôle de permissions explicites',
					caption:
						'L’extension IA optionnelle et les Orbs de Noura tournent en local avec Ollama ou BYOK, avec mémoire Markdown persistante, Grants signés et règle de deux.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs Standard Notes',
				paragraphs: [
					'Les deux applications sont libres et placent le chiffrement zéro-connaissance au premier plan. Elles divergent nettement sur ce qui reste gratuit, le stockage sur disque, le moteur de bureau et la richesse des outils quotidiens.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Standard Notes'],
					rows: [
						[
							'Licence et gouvernance',
							'Licence MIT libre (application de bureau et serveur de synchro)',
							'AGPL-3.0 (client) et GPL-3.0 (serveur) ; racheté par Proton (avril 2024)',
						],
						[
							'Fonctions du forfait gratuit',
							'Markdown complet, dossiers, cases à cocher, Tâches, Projets, Calendrier, transcription hors ligne, illimité en local',
							'Texte brut uniquement ; appareils et synchro illimités (Markdown, dossiers et listes payants)',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit ; E2EE hébergée 0 $ Gratuit (100 Mo), 4 $/mois an (48 $/an) Standard (1 Go), 8 $/mois an (96 $/an) Plus (10 Go) ; 0 $ auto-hébergé',
							'Gratuit 0 $ (texte brut) ; Productivity 90 $/an (Markdown, dossiers, listes) ; Professional 120 $/an (100 Go, YubiKey) ; hors Proton Unlimited',
						],
						[
							'Format de stockage et d’export',
							'Fichiers Markdown (.md) dans un dossier ; cache SQLite externe jetable',
							'Base chiffrée ; export officiel uniquement en JSON (déchiffré ou chiffré)',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe et diffs Git propres ; fichiers inchangés intacts',
							'Pas d’édition directe en .md ; export JSON et conversion requis',
						],
						[
							'Sécurité et chiffrement',
							'Synchro E2EE (X-Wing HPKE + XChaCha20-Poly1305) ; trousseau système ; code MIT',
							'E2EE zéro-connaissance audité ; 2FA + clés matérielles YubiKey (Pro) ; authentificateur 2FA intégré',
						],
						[
							'Synchro auto-hébergée',
							'Serveur Rust MIT officiel sur fichier SQLite unique ou PostgreSQL + S3',
							'Serveur auto-hébergé GPL-3.0 officiel (pile Docker)',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm intégrées gratuites : Tâches, Projets (Tableau, Liste, Fichiers), Calendrier',
							'Listes à cocher dès Productivity+ ; sans tableaux Projets ni Calendrier',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions 100 % hors ligne vers Markdown',
							'Aucune fonction intégrée',
						],
						[
							'IA et MCP',
							'Optionnel par dossier : Ollama local, BYOK, ChatGPT Plus/Pro, Orbs (Grants + règle de deux), noura mcp local',
							'Aucune (ni fonctions IA ni MCP)',
						],
						[
							'Interface bureau et plateformes',
							'Rust natif + egui sur macOS, Windows et Linux (iOS et Android sur la feuille de route)',
							'Bureau Electron / Web + iOS, Android et Web',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Quel espace chiffré choisir selon vos priorités',
				paragraphs: [
					'Gardez Standard Notes si vous utilisez des applications iOS, Android et Web au quotidien dès aujourd’hui, si vous voulez jusqu’à 100 Go de stockage chiffré adossé à Proton, si vous comptez sur les clés matérielles YubiKey et l’authentificateur 2FA intégré, ou si vous recherchez un coffre audité de longue date pour du texte brut et des feuilles de calcul.',
					'Choisissez Noura si vous refusez de payer 90 $/an simplement pour débloquer le Markdown, les dossiers et les listes à cocher, si vous voulez de vrais fichiers .md sur disque compatibles avec Git et vos éditeurs externes, si vous préférez une application Rust rapide sur macOS, Windows et Linux avec auto-hébergement MIT sur SQLite ou PostgreSQL, et si vous voulez Tâches, Projets, Calendrier, transcription hors ligne et Orbs optionnels sous contrôle local.',
					'Pour migrer vos notes depuis Standard Notes vers Noura, exportez une sauvegarde déchiffrée depuis Standard Notes, convertissez les entrées exportées en fichiers .md ordinaires (ou exportez vos notes en Markdown), puis ouvrez ce dossier directement dans Noura.',
				],
			},
		],
		takeaways: [
			'Standard Notes limite son forfait gratuit au texte brut et facture 90 $/an (Productivity) pour débloquer Markdown, dossiers et listes à cocher (toujours hors Proton Unlimited en 2026) ; Noura inclut Markdown, dossiers, listes, Tâches, Projets, Calendrier et transcription hors ligne gratuitement sous licence MIT.',
			'Standard Notes stocke vos notes dans une base chiffrée avec un export officiel uniquement en JSON ; Noura garde des fichiers .md ordinaires dans un dossier sur disque avec un cache SQLite jetable et une synchronisation E2EE.',
			'Standard Notes garde l’avantage sur ses apps mobiles/web mûres, 100 Go de stockage chiffré et le support YubiKey/2FA, tandis que Noura apporte une application Rust native, l’auto-hébergement MIT simple sur SQLite/PostgreSQL, la transcription hors ligne, le MCP local et les Orbs optionnels.',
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
				label: 'Auto-héberger la synchronisation Markdown chiffrée',
				href: '/fr/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Transcription de réunions gratuite et hors ligne',
				href: '/fr/blog/free-offline-meeting-transcription-macos-windows-linux/',
			},
		],
		faqs: [
			{
				question: 'Le Markdown est-il gratuit dans Standard Notes en 2026 ?',
				answer:
					'Non. Le forfait gratuit de Standard Notes n’autorise que le texte brut. Débloquer les éditeurs Markdown, l’éditeur riche Super, les listes à cocher, les dossiers, les tableurs, les pièces jointes et le Web Clipper demande le forfait Productivity (90 $/an) ou Professional (120 $/an). Dans Noura, Markdown, dossiers, listes à cocher, Tâches, Projets et Calendrier sont gratuits.',
			},
			{
				question: 'Standard Notes est-il inclus dans Proton Unlimited en 2026 ?',
				answer:
					'Non. Même si Proton a racheté Standard Notes en avril 2024, Standard Notes reste facturé à part en 2026 (90 $/an pour Productivity, 120 $/an pour Professional) et n’est pas intégré à Proton Unlimited.',
			},
			{
				question:
					'En quoi le stockage de fichiers de Noura diffère-t-il de Standard Notes ?',
				answer:
					'Standard Notes enregistre vos notes dans une base chiffrée et exporte ses sauvegardes au format JSON. Noura stocke chaque note, tâche, fiche de projet, entrée de calendrier et transcription en fichiers .md ordinaires dans un seul dossier sur disque, directement lisibles et modifiables avec Git, VS Code, Neovim et vos outils locaux.',
			},
			{
				question:
					'Noura offre-t-il un chiffrement de bout en bout comparable à Standard Notes ?',
				answer:
					'Noura chiffre tout le contenu synchronisé et les pièces jointes sur votre appareil avec X-Wing (ML-KEM-768 + X25519) HPKE et XChaCha20-Poly1305 avant l’envoi, de sorte que ni les serveurs hébergés ni un sync-server MIT auto-hébergé ne peuvent lire vos notes. Standard Notes conserve un historique plus long d’audits tiers indépendants, le support des clés YubiKey et un magasin local chiffré géré par l’application.',
			},
			{
				question:
					'Puis-je désactiver complètement l’IA dans Noura si je viens de Standard Notes ?',
				answer:
					'Oui. L’extension IA de Noura est optionnelle et s’active ou se coupe dossier par dossier dans Réglages > Extensions. Laissez-la désactivée pour un espace Markdown chiffré sans IA, ou utilisez des modèles locaux Ollama afin qu’aucun texte ne quitte jamais votre ordinateur.',
			},
		],
	},
};
