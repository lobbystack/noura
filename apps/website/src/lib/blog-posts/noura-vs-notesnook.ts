import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-notesnook',
		title:
			'Noura vs. Notesnook: Plain Markdown Files, MIT Sync, and Local-Authorized AI',
		metaTitle: 'Noura vs. Notesnook: Plain Markdown, E2EE & MIT Sync | Noura',
		description:
			'Compare Noura and Notesnook on plain Markdown vs. encrypted SQLite, self-hosting, GPL vs. MIT licensing, 2026 pricing, offline transcription, and Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Notesnook is one of the strongest privacy-first note apps available today, with zero-knowledge XChaCha20-Poly1305 encryption, open-source GPL clients, a generous free tier, and an explicit zero-AI stance. Noura shares the commitment to end-to-end encryption and open source, then takes a different architectural path: ordinary Markdown files in one folder on disk, a simple MIT self-hosted sync server, built-in Tasks, Projects, Calendar, offline transcription, and optional local-authorized Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-notesnook.webp',
			alt: 'Noura vs. Notesnook comparison graphic showing the Noura and Notesnook app marks side by side',
			caption:
				'Notesnook encrypts your library inside a local SQLite database across desktop, web, and mobile. Noura keeps notes, tasks, projects, calendar items, transcripts, and optional agent memory as plain Markdown files in one folder.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'what-notesnook-gets-right',
				heading: 'Why privacy-focused users trust Notesnook',
				paragraphs: [
					'Notesnook earns genuine respect in the privacy community. Its clients are open source under GPL-3.0 and its sync server is open source under AGPL-3.0. Every note and attachment is encrypted on your device with XChaCha20-Poly1305 and Argon2 key derivation before it reaches Notesnook’s servers, and you can inspect the code yourself.',
					'Its pricing and free tier are also unusually fair. The Free plan includes unlimited notes, unlimited devices, automatic sync, an encrypted Vault for sensitive entries, up to 100 note versions, and full Markdown export with frontmatter. Paid plans start at $1.99/mo ($19.99/yr) for Essential, followed by Pro at $6.99/mo ($69.99/yr) with 10 GB/mo of attachment uploads, App Lock, and custom themes, and Believer at $8.99/mo ($89.99/yr). Notesnook also ships mature apps on macOS, Windows, Linux, Web, iOS, and Android.',
					'Finally, Notesnook takes a strict zero-AI position. If you want an encrypted notebook that refuses to wire cloud chatbots into your private writing, Notesnook states that boundary clearly and sticks to it.',
				],
				figure: {
					src: '/blog/apps/notesnook.webp',
					alt: 'Notesnook dark-mode desktop interface showing Notebooks and Tags sidebar, note list with colored tags, and rich editor with a checklist, callout, and table',
					caption:
						'Notesnook in dark mode with notebooks, reminders, and colored tags on the left, a searchable note list in the middle, and a rich editor displaying checklists, callouts, and tables.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'markdown-files-vs-encrypted-sqlite',
				heading: 'Plain Markdown files on disk vs. an encrypted SQLite database',
				paragraphs: [
					'The biggest architectural split between the two apps is how your notes live on your computer. Notesnook stores your library inside an encrypted SQLite and WatermelonDB database managed by the app. That keeps data encrypted at rest on disk inside Notesnook’s own store, yet it separates your notes from the rest of your filesystem. You cannot open a live Notesnook note in VS Code or Neovim, commit your folder to Git, grep it from a terminal, or point a local script at it without running an export first.',
					'Noura treats an ordinary folder of .md files on your drive as the canonical workspace. Every note, task, project brief, calendar entry, meeting transcript, and optional AI conversation is a readable Markdown file in folders you name yourself. Unchanged notes stay byte-for-byte identical when opened and closed, and stable object IDs survive file moves and renames inside Noura or Finder.',
					'Noura still uses SQLite for fast full-text search, strictly outside your workspace folder as a disposable cache. Delete every index.sqlite file on disk and Noura rebuilds the exact same state from your plain Markdown files. For local at-rest protection on your machine, Noura relies on your operating system’s full-disk encryption (FileVault, BitLocker, or LUKS), while encrypting every byte on your device with X-Wing HPKE and XChaCha20-Poly1305 before sync leaves your computer.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every note, task, project brief, calendar entry, and transcript in Noura lives as a plain Markdown file you can inspect with Git, VS Code, or any text editor.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'self-hosting-and-security-posture',
				heading: 'Self-hosting simplicity, MIT licensing, and audit posture',
				paragraphs: [
					'Both projects publish their server source code, yet running your own sync server looks very different in practice. Notesnook’s AGPL-3.0 server is publicly available, though the team marks self-hosting as unsupported. Deploying it yourself requires running a MongoDB replica set alongside S3 or MinIO object storage and multiple supporting services, which is heavy for a personal VPS or homelab.',
					'Noura’s official sync-server is MIT open source, written in Rust, and supported as a first-class deployment path. Start it on a single $5 VPS with no database URL and it stores ciphertext in one embedded SQLite file with a local blobs folder. When a team needs multiple nodes, the same binary switches to PostgreSQL and any S3-compatible bucket. Both Noura’s desktop app and sync server use the permissive MIT license, avoiding copyleft restrictions if you build internal plugins or host sync for a company.',
					'On security verification, it helps to be candid about both tools. Notesnook has strong cryptographic primitives and open source code, yet it still has not published an independent third-party security audit. Noura is newer and open for direct inspection under MIT, keeping decryption keys in your OS credential store and never sending plaintext to sync-server.',
				],
			},
			{
				id: 'free-workflows-and-wasm-plugins',
				heading:
					'Checklists, Tasks, Projects, Calendar, and offline transcription without paywalls',
				paragraphs: [
					'Notesnook’s free tier is generous on note count and device sync, yet several everyday writing and planning features sit behind Essential ($1.99/mo) or higher. Free users hit a cap of 50 notebooks and 50 tags, a 50 MB/mo attachment ceiling, and paywalls on checkable task lists, outline lists, callouts, and recurring reminders. Beyond notes and reminders, Notesnook intentionally leaves out project boards, calendars, and audio transcription.',
					'Noura’s native Rust and egui desktop app is free and unlimited offline with no notebook limit, no tag limit, and no paywall on checklists or callouts. Beyond files, search, and the WYSIWYG Markdown editor, each workflow ships as an optional WebAssembly plugin running in Wasmtime on the same capability boundary available to third-party Rust and TypeScript plugins. Enable only what you need per folder in Settings > Plugins:',
				],
				bullets: [
					'Tasks provides dedicated Today, Next 7 days, All, and My lists views with due dates, priorities, and links straight to your notes.',
					'Projects organizes multi-step work across Board, List, and Files views backed by the same Markdown folder.',
					'Calendar renders month, week, and day grids alongside dated tasks with zero third-party glue.',
					'Dictation and Meeting Transcription capture microphone or system audio completely offline on your computer and save plain Markdown transcripts directly into your folder.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura native Tasks plugin showing Today, Next 7 days, All, and My lists views inside the Rust desktop app',
					caption:
						'Noura Tasks runs as a free built-in WebAssembly plugin with native desktop views backed by plain Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'zero-ai-vs-local-authorized-ai',
				heading: 'Zero AI vs. optional, local-authorized AI and Orbs',
				paragraphs: [
					'Many people pick Notesnook specifically because it refuses to bolt cloud AI onto encrypted notes. That skepticism is healthy: sending private notes silently to a remote model defeats the point of end-to-end encryption, and handing workspace files to hosted cloud agent VMs exposes years of personal context to vendor shutdowns or breaches.',
					'Noura approaches the same privacy requirement from a modular angle. First, the AI plugin is optional and disabled or enabled per folder. If you want a strictly zero-AI encrypted Markdown workspace, leave the AI plugin off and nothing in Noura ever talks to a model.',
					'Second, when you do want automation, Noura keeps plaintext authorization on your own device. Offline Dictation and Meeting Transcription process audio locally with zero network calls. For chat and long-running agents (Orbs), you can run completely offline with local Ollama models, or connect your own API keys (BYOK) or ChatGPT Plus/Pro sign-in.',
					'An Orb is a plain Markdown file with instructions that keeps persistent Markdown memory inside your folder and runs on demand, on a schedule, or when a workspace event fires (such as a finished meeting transcript). Permission checks run in Noura’s Rust runtime: signed per-device Grants restrict which folders, tools, and hosts an Orb can touch, and the Rule of Two pauses outbound network calls whenever a run reads untrusted external input. External coding agents can also work over local noura mcp or directly on your folder on disk.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura’s AI plugin and Orbs are optional per folder, run locally with Ollama or BYOK, and enforce signed Grants plus Rule of Two checks in Rust.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'pricing-and-platforms',
				heading: '2026 pricing and platform trade-offs',
				paragraphs: [
					'Notesnook’s paid plans are hard to beat on price for solo mobile-and-desktop note sync. Essential costs $1.99/mo ($19.99/yr) to lift notebook/tag limits and unlock task lists, callouts, and recurring reminders. Pro costs $6.99/mo ($69.99/yr) with 10 GB/mo uploads, App Lock, and themes; Believer is $8.99/mo ($89.99/yr).',
					'Noura’s desktop app is free and unlimited offline under the MIT license with no account required, and self-hosting the MIT sync server costs $0 in license fees. Hosted end-to-end encrypted sync starts with a Free tier ($0, 100 MB, 1 workspace, up to 4 members), followed by Standard ($4/mo billed yearly or $5 monthly, 1 GB, up to 20 members) and Plus ($8/mo yearly or $10 monthly, 10 GB, 10 workspaces, up to 20 members).',
					'Platform availability is where Notesnook holds a clear lead today. Notesnook already has mature iOS, Android, and Web apps alongside macOS, Windows, and Linux. Noura ships fast native Rust desktop apps for macOS, Windows, and Linux right now, while iOS and Android clients are still ahead on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. Notesnook',
				paragraphs: [
					'Both apps prioritize open source code and zero-knowledge end-to-end encryption. They diverge on file storage, self-hosting ergonomics, workflow scope, mobile readiness, and optional local-authorized AI.',
				],
				table: {
					headers: ['Capability', 'Noura', 'Notesnook'],
					rows: [
						[
							'License',
							'MIT (desktop app and official sync server)',
							'GPL-3.0 (clients) and AGPL-3.0 (server)',
						],
						[
							'Local storage format',
							'Plain Markdown (.md) files in one folder; disposable external SQLite cache',
							'Encrypted SQLite / WatermelonDB database (Markdown + frontmatter via export)',
						],
						[
							'External editors & Git',
							'Full direct editing and clean Git diffs; byte-for-byte preservation',
							'No live .md folder editing; requires manual export',
						],
						[
							'Encryption & audit status',
							'E2EE sync (X-Wing HPKE + XChaCha20-Poly1305); OS disk encryption locally; open MIT code',
							'Zero-knowledge E2EE (XChaCha20-Poly1305 + Argon2); Vault; no independent audit published yet',
						],
						[
							'Self-hosted sync',
							'Supported MIT Rust server on single SQLite file or PostgreSQL + S3',
							'Marked unsupported; requires MongoDB replica set + S3/MinIO stack',
						],
						[
							'2026 pricing',
							'Free unlimited desktop; hosted E2EE $0 Free (100 MB), $4/mo yr Standard (1 GB), $8/mo yr Plus (10 GB); $0 self-host',
							'Free $0 (50 notebooks/tags, 50 MB/mo); Essential $1.99/mo ($19.99/yr); Pro $6.99/mo ($69.99/yr); Believer $8.99/mo ($89.99/yr)',
						],
						[
							'Checklists, Tasks & Projects',
							'Free built-in checklists, Tasks (Today, Next 7 days, All, My lists), Projects (Board, List, Files), Calendar',
							'Checkable task lists, outline lists, callouts, and recurring reminders require Essential+; no Projects or Calendar',
						],
						[
							'Voice & Transcription',
							'Built-in 100% offline Dictation & Meeting Transcription to Markdown',
							'None built in',
						],
						[
							'AI & MCP',
							'Optional per folder: local Ollama, BYOK, ChatGPT Plus/Pro, Orbs (Grants + Rule of Two), local noura mcp',
							'Explicit zero-AI stance (no AI features or MCP)',
						],
						[
							'Desktop runtime',
							'Native Rust + egui (fast startup, low RAM)',
							'Electron / web-based desktop app',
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
				id: 'which-one-fits',
				heading: 'Which encrypted workspace fits your setup',
				paragraphs: [
					'Stay with Notesnook if you need mature iOS, Android, and Web apps today, want an app-managed encrypted local database with an in-app Vault and App Lock, prefer a strict zero-AI product by policy, or want $19.99/yr Essential sync for pure note-taking.',
					'Choose Noura if you want plain Markdown files on disk that work directly with Git, VS Code, and terminal tools, a simple MIT self-hosted sync server on SQLite or PostgreSQL, a native Rust desktop app on macOS, Windows, and Linux with free built-in Tasks, Projects, Calendar, and offline meeting transcription, and the option to run local-authorized Orbs agents (or switch AI off completely).',
					'To try Noura with your Notesnook notes, export your notebooks from Notesnook as Markdown with frontmatter, drop the exported folder onto your drive, and open it in Noura.',
				],
			},
		],
		takeaways: [
			'Notesnook encrypts notes inside a local SQLite/WatermelonDB store and ships mature mobile apps with a strict zero-AI stance; Noura keeps plain Markdown files in one folder on disk with a disposable SQLite cache.',
			'Notesnook marks self-hosting unsupported (requiring MongoDB replica sets and S3/MinIO) and paywalls checkable task lists and recurring reminders behind Essential+; Noura ships a supported MIT SQLite/PostgreSQL sync server and free built-in Tasks, Projects, Calendar, and offline transcription.',
			'In Noura, AI is optional per folder: leave it off for a zero-AI workspace, or run local Ollama, BYOK, and Orbs under signed Grants, Rule of Two checks, and local noura mcp.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Joplin',
				href: '/blog/noura-vs-joplin/',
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
				label: 'Sandboxing AI agents with the Rule of Two',
				href: '/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: 'Does Notesnook store plain Markdown files on disk?',
				answer:
					'No. Notesnook stores your notes inside an encrypted local SQLite/WatermelonDB database managed by the app. You can export notes to Markdown with frontmatter whenever you like, whereas Noura reads and writes plain .md files directly in your folder with no export step.',
			},
			{
				question: 'Can I use Noura with zero AI if I have the same privacy standards as Notesnook?',
				answer:
					'Yes. Noura’s AI plugin is optional and toggled per folder in Settings > Plugins. Leave it disabled and Noura never sends any data to an AI provider. Offline Dictation and Meeting Transcription also run locally on your machine with zero cloud uploads, and if you ever enable AI, you can run fully offline with Ollama.',
			},
			{
				question: 'How does self-hosting compare between Noura and Notesnook?',
				answer:
					'Notesnook’s AGPL-3.0 server is open source, though the Notesnook team marks self-hosting as unsupported and it requires a MongoDB replica set plus S3 or MinIO. Noura’s official MIT sync-server is a single Rust binary that runs out of the box on SQLite on a $5 VPS, or scales to PostgreSQL and S3.',
			},
			{
				question: 'What features are behind a paywall in Notesnook Free vs. Noura?',
				answer:
					'Notesnook Free offers unlimited notes and devices with sync, yet limits you to 50 notebooks, 50 tags, and 50 MB/mo of attachments, and requires Essential ($1.99/mo or $19.99/yr) for checkable task lists, outline lists, callouts, and recurring reminders. Noura’s MIT desktop app has no notebook, tag, or checklist limits offline, and includes Tasks, Projects, Calendar, and offline transcription for free.',
			},
			{
				question: 'Can I move my notes from Notesnook to Noura?',
				answer:
					'Yes. Notesnook’s free tier supports full Markdown export with YAML frontmatter. Export your notes to a local folder and open that folder directly in Noura on macOS, Windows, or Linux.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-notesnook',
		title:
			'Noura vs Notesnook : fichiers Markdown, synchro MIT et IA autorisée en local',
		metaTitle: 'Noura vs Notesnook : Markdown, E2EE et synchro MIT | Noura',
		description:
			'Comparez Noura et Notesnook : fichiers Markdown contre SQLite chiffré, auto-hébergement, GPL vs MIT, tarifs 2026, transcription hors ligne et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Notesnook compte parmi les meilleures applications de notes axées sur la vie privée, avec un chiffrement zéro-connaissance XChaCha20-Poly1305, des clients libres sous licence GPL, un forfait gratuit généreux et une position assumée sans IA. Noura partage cet engagement envers le chiffrement de bout en bout et le code libre, avec une architecture différente : de vrais fichiers Markdown dans un dossier sur disque, un serveur de synchronisation MIT simple à auto-héberger, Tâches, Projets, Calendrier, transcription hors ligne et agents Orbs optionnels autorisés en local.',
		heroVisual: {
			src: '/blog/noura-vs-notesnook.webp',
			alt: 'Visuel comparatif Noura et Notesnook présentant les icônes des deux applications côte à côte',
			caption:
				'Notesnook chiffre votre bibliothèque dans une base SQLite locale sur ordinateur, web et mobile. Noura range notes, tâches, projets, calendrier, transcriptions et mémoire d’agents optionnelle en fichiers Markdown ordinaires.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'what-notesnook-gets-right',
				heading: 'Pourquoi les adeptes de la vie privée font confiance à Notesnook',
				paragraphs: [
					'Notesnook mérite sa réputation dans la communauté vie privée. Ses applications clientes sont libres sous licence GPL-3.0 et son serveur de synchronisation sous AGPL-3.0. Chaque note et pièce jointe est chiffrée sur votre appareil avec XChaCha20-Poly1305 et dérivation de clé Argon2 avant d’atteindre les serveurs de Notesnook, et chacun peut auditer le code.',
					'Ses tarifs et son offre gratuite sont aussi remarquablement justes. Le forfait Gratuit donne droit à des notes illimitées, un nombre illimité d’appareils, la synchronisation automatique, un coffre (Vault) chiffré pour les notes sensibles, 100 versions d’historique et l’export Markdown complet avec en-tête YAML (frontmatter). Les forfaits payants démarrent à 1,99 $/mois (19,99 $/an) pour Essential, suivis de Pro à 6,99 $/mois (69,99 $/an) avec 10 Go/mois de pièces jointes, verrouillage de l’application et thèmes, puis Believer à 8,99 $/mois (89,99 $/an). Notesnook propose déjà des applications mûres sur macOS, Windows, Linux, le Web, iOS et Android.',
					'Enfin, Notesnook affiche une politique stricte sans IA. Si vous cherchez un carnet chiffré qui refuse de brancher des assistants infonuagiques sur vos textes privés, Notesnook fixe cette règle clairement et s’y tient.',
				],
				figure: {
					src: '/blog/apps/notesnook.webp',
					alt: 'Interface bureau de Notesnook en mode sombre affichant la barre latérale Notebooks et Tags, la liste des notes avec étiquettes colorées et l’éditeur riche avec liste à cocher, encadré et tableau',
					caption:
						'Notesnook en mode sombre avec carnets, rappels et étiquettes colorées à gauche, liste de notes au centre et éditeur riche affichant listes à cocher, encadrés et tableaux.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'markdown-files-vs-encrypted-sqlite',
				heading: 'Fichiers Markdown sur disque contre base SQLite chiffrée',
				paragraphs: [
					'La principale différence d’architecture porte sur la façon dont vos notes résident sur votre ordinateur. Notesnook stocke votre bibliothèque dans une base locale chiffrée SQLite et WatermelonDB gérée par l’application. Les données restent chiffrées au repos dans le magasin propre à Notesnook, mais vos textes vivent séparés du reste de votre système de fichiers. Impossible d’ouvrir une note Notesnook en direct dans VS Code ou Neovim, de suivre votre dossier dans Git, de le fouiller avec grep ou d’y brancher un script local sans passer par un export.',
					'Noura fait d’un dossier ordinaire de fichiers .md sur votre disque la source de vérité. Chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et conversation IA optionnelle correspond à un fichier Markdown lisible dans les sous-dossiers que vous organisez. Les notes inchangées demeurent identiques octet pour octet à l’ouverture et à la fermeture, et des identifiants stables survivent aux déplacements et renommages dans Noura ou le Finder.',
					'Noura utilise aussi SQLite pour la recherche plein texte rapide, mais strictement en dehors du dossier de travail comme cache jetable. Supprimez chaque fichier index.sqlite sur disque et Noura reconstruit exactement le même état depuis vos fichiers Markdown. Pour le chiffrement au repos sur votre ordinateur, Noura s’appuie sur le chiffrement de disque du système (FileVault, BitLocker ou LUKS), tout en chiffrant chaque octet sur votre appareil avec X-Wing HPKE et XChaCha20-Poly1305 avant tout envoi de synchronisation.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant des dossiers Markdown ordinaires à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque note, tâche, fiche de projet, entrée de calendrier et transcription dans Noura vit comme un fichier Markdown lisible avec Git, VS Code ou n’importe quel éditeur.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'self-hosting-and-security-posture',
				heading: 'Auto-hébergement, licence MIT et posture d’audit',
				paragraphs: [
					'Les deux projets publient le code source de leur serveur, mais l’auto-hébergement demande des efforts très différents. Le serveur AGPL-3.0 de Notesnook est public, mais l’équipe indique que l’auto-hébergement n’est pas officiellement pris en charge. Le déployer exige un replica set MongoDB, un stockage objet S3 ou MinIO et plusieurs services annexes, ce qui reste lourd pour un petit VPS ou un serveur domestique.',
					'Le serveur officiel sync-server de Noura est publié sous licence MIT, écrit en Rust et pris en charge comme mode de déploiement de plein droit. Lancez-le sur un VPS à 5 $ sans URL de base de données : il enregistre les blocs chiffrés dans un simple fichier SQLite et un dossier local. Quand une équipe a besoin de plusieurs nœuds, le même binaire bascule vers PostgreSQL et n’importe quel compartiment compatible S3. L’application et le serveur utilisent tous deux la licence MIT, sans contrainte copyleft pour créer des extensions internes ou héberger la synchronisation en entreprise.',
					'Côté vérification de sécurité, la transparence s’impose pour les deux projets. Notesnook repose sur des primitives cryptographiques éprouvées et du code ouvert, mais n’a pas encore publié d’audit de sécurité indépendant réalisé par un tiers. Noura est plus récent et entièrement auditable sous licence MIT, en gardant les clés de déchiffrement dans le trousseau du système sans jamais envoyer de texte en clair au serveur de synchronisation.',
				],
			},
			{
				id: 'free-workflows-and-wasm-plugins',
				heading:
					'Listes à cocher, Tâches, Projets, Calendrier et transcription hors ligne sans mur payant',
				paragraphs: [
					'Le forfait gratuit de Notesnook est généreux sur le nombre de notes et d’appareils synchronisés, mais plusieurs fonctions quotidiennes restent réservées à Essential (1,99 $/mois) ou plus. Les comptes gratuits sont plafonnés à 50 carnets, 50 étiquettes et 50 Mo/mois de pièces jointes, et les listes de tâches à cocher, listes hiérarchiques, encadrés (callouts) et rappels récurrents sont payants. Au-delà des notes et rappels, Notesnook n’inclut ni tableaux de projet, ni calendrier, ni transcription vocale.',
					'L’application de bureau native Rust et egui de Noura est gratuite et illimitée hors ligne, sans plafond de carnets ou d’étiquettes et sans mur payant sur les cases à cocher ou les encadrés. Au-delà des fichiers, de la recherche et de l’éditeur Markdown visuel, chaque outil est une extension WebAssembly optionnelle exécutée dans Wasmtime sur la même frontière de permissions que les extensions tierces en Rust ou TypeScript. Activez uniquement ce qui sert dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Tâches offre les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Toutes (All) et Mes listes (My lists) avec échéances, priorités et liens vers vos notes.',
					'Projets organise vos chantiers en vues Tableau (Board), Liste (List) et Fichiers (Files) adossées au même dossier Markdown.',
					'Calendrier affiche des grilles mois, semaine et jour avec vos tâches datées sans bricolage tiers.',
					'Dictée et Transcription de réunions enregistrent le micro ou l’audio système entièrement hors ligne sur votre poste et écrivent une transcription Markdown directement dans votre dossier.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Extension native Tâches de Noura affichant les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes dans l’application Rust',
					caption:
						'Noura Tâches fonctionne comme une extension WebAssembly gratuite et intégrée, avec des vues natives adossées à des fichiers Markdown.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'zero-ai-vs-local-authorized-ai',
				heading: 'Politique sans IA contre IA optionnelle et Orbs autorisés en local',
				paragraphs: [
					'Beaucoup choisissent Notesnook précisément parce qu’il refuse de greffer une IA infonuagique sur des notes chiffrées. Cette prudence est fondée : envoyer discrètement des notes privées vers un modèle distant ruine l’intérêt du chiffrement de bout en bout, et confier son dossier à une machine virtuelle d’agent hébergée expose des années de travail aux fermetures de service ou aux fuites.',
					'Noura répond à cette exigence par la modularité. D’abord, l’extension IA est optionnelle et s’active ou se coupe dossier par dossier. Si vous voulez un espace Markdown chiffré sans aucune IA, laissez l’extension désactivée et rien dans Noura ne contactera jamais un modèle.',
					'Ensuite, lorsque vous souhaitez automatiser des tâches, l’autorisation sur le texte en clair reste sur votre appareil. La dictée et la transcription de réunions tournent hors ligne sans le moindre appel réseau. Pour le chat et les agents durables (Orbs), vous pouvez rester entièrement hors ligne avec des modèles locaux Ollama, ou brancher vos propres clés API (BYOK) ou une connexion ChatGPT Plus/Pro.',
					'Un Orb est un simple fichier Markdown d’instructions qui conserve sa mémoire à long terme en Markdown dans votre dossier et tourne à la demande, selon un horaire ou sur un événement (comme la fin d’une transcription de réunion). Les garde-fous s’appliquent dans le moteur Rust : des autorisations signées par appareil (Grants) limitent les dossiers, outils et hôtes réseau accessibles, et la règle de deux (Rule of Two) met en pause tout appel sortant dès qu’une exécution lit une source externe non fiable. Les agents externes peuvent aussi passer par noura mcp en local ou éditer directement le dossier.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interface IA et Orbs de Noura travaillant directement sur les fichiers Markdown locaux sous contrôle de permissions explicites',
					caption:
						'L’extension IA et les Orbs de Noura restent optionnels par dossier, tournent en local avec Ollama ou BYOK et appliquent les Grants signés et la règle de deux en Rust.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'pricing-and-platforms',
				heading: 'Tarifs 2026 et couverture des plateformes',
				paragraphs: [
					'Pour la simple synchronisation de notes entre mobile et ordinateur, les tarifs payants de Notesnook restent très accessibles. Essential revient à 1,99 $/mois (19,99 $/an) pour lever les limites de carnets/étiquettes et débloquer listes à cocher, encadrés et rappels récurrents. Pro coûte 6,99 $/mois (69,99 $/an) avec 10 Go/mois d’envois, verrouillage d’application et thèmes ; Believer est à 8,99 $/mois (89,99 $/an).',
					'L’application de bureau de Noura est gratuite et illimitée hors ligne sous licence MIT sans compte, et l’auto-hébergement du serveur MIT coûte 0 $ en licence. La synchronisation chiffrée de bout en bout hébergée démarre avec Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres), suivi de Standard (4 $/mois en annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres).',
					'Sur les plateformes, Notesnook garde une longueur d’avance aujourd’hui grâce à ses applications iOS, Android et Web déjà mûres en plus de macOS, Windows et Linux. Noura propose des applications de bureau natives en Rust sur macOS, Windows et Linux dès maintenant, tandis qu’iOS et Android suivent sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs Notesnook',
				paragraphs: [
					'Les deux applications misent sur le code libre et le chiffrement zéro-connaissance. Elles se distinguent sur le stockage des fichiers, la facilité d’auto-hébergement, l’étendue des outils intégrés, le mobile et l’IA locale optionnelle.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Notesnook'],
					rows: [
						[
							'Licence',
							'MIT (application de bureau et serveur de synchro officiel)',
							'GPL-3.0 (clients) et AGPL-3.0 (serveur)',
						],
						[
							'Stockage local',
							'Fichiers Markdown (.md) dans un dossier ; cache SQLite externe jetable',
							'Base chiffrée SQLite / WatermelonDB (Markdown + frontmatter par export)',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe et diffs Git propres ; fichiers inchangés intacts',
							'Pas d’édition directe en .md ; export manuel requis',
						],
						[
							'Chiffrement et audit',
							'Synchro E2EE (X-Wing HPKE + XChaCha20-Poly1305) ; chiffrement disque OS en local ; code MIT',
							'E2EE zéro-connaissance (XChaCha20-Poly1305 + Argon2) ; Vault ; pas encore d’audit tiers publié',
						],
						[
							'Synchro auto-hébergée',
							'Serveur Rust MIT pris en charge sur un fichier SQLite ou PostgreSQL + S3',
							'Indiquée non prise en charge ; exige replica set MongoDB + S3/MinIO',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité ; E2EE hébergée 0 $ Gratuit (100 Mo), 4 $/mois an Standard (1 Go), 8 $/mois an Plus (10 Go) ; 0 $ auto-hébergé',
							'Gratuit 0 $ (50 carnets/étiquettes, 50 Mo/mois) ; Essential 1,99 $/mois (19,99 $/an) ; Pro 6,99 $/mois (69,99 $/an) ; Believer 8,99 $/mois (89,99 $/an)',
						],
						[
							'Listes, Tâches et Projets',
							'Cases à cocher gratuites, Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes), Projets (Tableau, Liste, Fichiers), Calendrier',
							'Listes à cocher, listes hiérarchiques, encadrés et rappels récurrents dès Essential+ ; sans Projets ni Calendrier',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions 100 % hors ligne vers Markdown',
							'Aucune fonction intégrée',
						],
						[
							'IA et MCP',
							'Optionnel par dossier : Ollama local, BYOK, ChatGPT Plus/Pro, Orbs (Grants + règle de deux), noura mcp local',
							'Position stricte sans IA (aucune fonction IA ni MCP)',
						],
						[
							'Moteur de bureau',
							'Rust natif + egui (démarrage rapide, faible mémoire)',
							'Application Electron / web',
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
				id: 'which-one-fits',
				heading: 'Quel espace chiffré correspond à votre usage',
				paragraphs: [
					'Gardez Notesnook si vous avez besoin aujourd’hui d’applications iOS, Android et Web mûres, si vous voulez une base locale chiffrée gérée par l’application avec Vault et verrouillage intégré, si vous préférez un outil garanti sans IA par principe, ou si le forfait Essential à 19,99 $/an couvre tout votre besoin de prise de notes.',
					'Choisissez Noura si vous voulez de vrais fichiers Markdown sur disque compatibles avec Git, VS Code et le terminal, un serveur de synchronisation MIT simple à auto-héberger sur SQLite ou PostgreSQL, une application Rust native sur macOS, Windows et Linux avec Tâches, Projets, Calendrier et transcription hors ligne gratuits, et la liberté d’utiliser des agents Orbs autorisés en local (ou de couper complètement l’IA).',
					'Pour tester Noura avec vos notes Notesnook, exportez vos carnets en Markdown avec frontmatter depuis Notesnook, placez le dossier sur votre disque et ouvrez-le directement dans Noura.',
				],
			},
		],
		takeaways: [
			'Notesnook chiffre vos notes dans une base locale SQLite/WatermelonDB et offre des apps mobiles mûres avec une ligne stricte sans IA ; Noura garde des fichiers Markdown ordinaires dans un dossier sur disque avec un cache SQLite jetable.',
			'Notesnook indique son auto-hébergement non pris en charge (avec MongoDB replica set et S3/MinIO) et rend payants les listes à cocher et rappels récurrents dès Essential+ ; Noura fournit un serveur MIT officiel sur SQLite/PostgreSQL et inclut Tâches, Projets, Calendrier et transcription hors ligne gratuitement.',
			'Dans Noura, l’IA s’active ou se coupe dossier par dossier : laissez-la éteinte pour un espace sans IA, ou utilisez Ollama local, BYOK et les Orbs sous Grants signés, règle de deux et noura mcp local.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Joplin',
				href: '/fr/blog/noura-vs-joplin/',
			},
			{
				label: 'Auto-héberger la synchronisation Markdown chiffrée',
				href: '/fr/blog/self-host-end-to-end-encrypted-markdown-sync/',
			},
			{
				label: 'Pourquoi SQLite est un cache jetable dans Noura',
				href: '/fr/blog/sqlite-is-a-disposable-cache-not-our-database/',
			},
			{
				label: 'Isoler les agents IA avec la règle de deux',
				href: '/fr/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: 'Notesnook enregistre-t-il de vrais fichiers Markdown sur disque ?',
				answer:
					'Non. Notesnook stocke vos notes dans une base locale chiffrée SQLite/WatermelonDB gérée par l’application. Vous pouvez exporter vos notes en Markdown avec frontmatter à tout moment, tandis que Noura lit et écrit directement des fichiers .md ordinaires dans votre dossier sans étape d’export.',
			},
			{
				question:
					'Puis-je utiliser Noura sans aucune IA si j’ai les mêmes exigences que sur Notesnook ?',
				answer:
					'Oui. L’extension IA de Noura est optionnelle et se règle dossier par dossier dans Réglages > Extensions. Laissez-la désactivée et Noura n’envoie jamais rien à un modèle. La dictée et la transcription de réunions tournent aussi 100 % hors ligne sur votre machine, et si vous activez l’IA plus tard, vous pouvez rester entièrement hors ligne avec Ollama.',
			},
			{
				question:
					'Comment se compare l’auto-hébergement entre Noura et Notesnook ?',
				answer:
					'Le serveur AGPL-3.0 de Notesnook est libre, mais l’équipe le déclare non pris en charge et son déploiement demande un replica set MongoDB plus S3 ou MinIO. Le serveur officiel sync-server de Noura est un unique binaire Rust sous licence MIT qui démarre sur SQLite sur un VPS à 5 $, ou passe à PostgreSQL et S3.',
			},
			{
				question:
					'Quelles fonctions sont payantes dans Notesnook Gratuit par rapport à Noura ?',
				answer:
					'Notesnook Gratuit inclut des notes et appareils illimités avec synchro, mais limite les carnets à 50, les étiquettes à 50 et les pièces jointes à 50 Mo/mois, tout en réservant les listes de tâches à cocher, listes hiérarchiques, encadrés et rappels récurrents à Essential (1,99 $/mois ou 19,99 $/an). L’application de bureau MIT de Noura n’a aucun plafond hors ligne et inclut Tâches, Projets, Calendrier et transcription hors ligne gratuitement.',
			},
			{
				question: 'Puis-je migrer mes notes de Notesnook vers Noura ?',
				answer:
					'Oui. Le forfait gratuit de Notesnook autorise l’export complet en Markdown avec en-tête YAML (frontmatter). Exportez vos notes vers un dossier local puis ouvrez ce dossier directement dans Noura sur macOS, Windows ou Linux.',
			},
		],
	},
	es: {
		slug: 'noura-vs-notesnook',
		title:
			'Noura vs. Notesnook: archivos Markdown planos, sincronización MIT e IA autorizada en local',
		metaTitle: 'Noura vs. Notesnook: Markdown plano, E2EE y sincronización MIT | Noura',
		description:
			'Compara Noura y Notesnook: Markdown plano frente a SQLite cifrado, autoalojamiento, GPL frente a MIT, precios 2026, transcripción sin conexión y Orbs.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Notesnook es una de las aplicaciones de notas centradas en privacidad más sólidas disponibles hoy, con cifrado de conocimiento cero XChaCha20-Poly1305, clientes de código abierto GPL, un plan gratuito generoso y una postura explícita sin IA. Noura comparte ese compromiso con el cifrado de extremo a extremo y el código abierto, pero toma otro camino técnico: archivos Markdown comunes en una carpeta del disco, un servidor de sincronización MIT fácil de autoalojar, Tareas, Proyectos, Calendario, transcripción sin conexión y agentes Orbs opcionales autorizados en local.',
		heroVisual: {
			src: '/blog/noura-vs-notesnook.webp',
			alt: 'Gráfico comparativo de Noura y Notesnook con las marcas de ambas aplicaciones lado a lado',
			caption:
				'Notesnook cifra tu biblioteca dentro de una base SQLite local en escritorio, web y móvil. Noura guarda notas, tareas, proyectos, calendario, transcripciones y memoria opcional de agentes como archivos Markdown planos en una carpeta.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'what-notesnook-gets-right',
				heading: 'Por qué quienes priorizan la privacidad confían en Notesnook',
				paragraphs: [
					'Notesnook se ha ganado un respeto merecido en la comunidad de privacidad. Sus clientes tienen licencia GPL-3.0 y su servidor de sincronización es código abierto bajo AGPL-3.0. Cada nota y adjunto se cifra en tu dispositivo con XChaCha20-Poly1305 y derivación de claves Argon2 antes de llegar a los servidores de Notesnook, y puedes revisar el código tú mismo.',
					'Sus precios y plan gratuito también son inusualmente justos. El plan Free incluye notas ilimitadas, dispositivos ilimitados, sincronización automática, una bóveda cifrada (Vault) para entradas sensibles, hasta 100 versiones por nota y exportación completa a Markdown con frontmatter. Los planes de pago empiezan en $1.99/mes ($19.99/año) con Essential, seguidos por Pro a $6.99/mes ($69.99/año) con 10 GB/mes de carga de adjuntos, bloqueo de app y temas propios, y Believer a $8.99/mes ($89.99/año). Además, Notesnook ya cuenta con apps maduras en macOS, Windows, Linux, Web, iOS y Android.',
					'Por último, Notesnook mantiene una postura estricta sin IA. Si buscas una libreta cifrada que se niegue a conectar chatbots en la nube a tus textos privados, Notesnook deja ese límite claro y lo cumple.',
				],
				figure: {
					src: '/blog/apps/notesnook.webp',
					alt: 'Interfaz de escritorio de Notesnook en modo oscuro mostrando la barra lateral de Notebooks y Tags, la lista de notas con etiquetas de colores y el editor enriquecido con lista de tareas, recuadro y tabla',
					caption:
						'Notesnook en modo oscuro con libretas, recordatorios y etiquetas de color a la izquierda, lista de notas con búsqueda al centro y editor enriquecido con casillas, recuadros y tablas.',
					width: 1920,
					height: 1204,
				},
			},
			{
				id: 'markdown-files-vs-encrypted-sqlite',
				heading: 'Archivos Markdown planos en disco frente a una base SQLite cifrada',
				paragraphs: [
					'La mayor diferencia arquitectónica entre ambas apps es cómo viven tus notas en el equipo. Notesnook guarda tu biblioteca dentro de una base SQLite y WatermelonDB cifrada gestionada por la propia app. Eso mantiene los datos cifrados en reposo dentro del almacén de Notesnook, pero separa tus notas del resto del sistema de archivos. No puedes abrir una nota viva de Notesnook en VS Code o Neovim, subir tu carpeta a Git, buscar con grep desde la terminal ni correr un script local sin exportar primero.',
					'Noura trata una carpeta común de archivos .md en tu disco como el espacio de trabajo principal. Cada nota, tarea, ficha de proyecto, evento de calendario, transcripción de reunión y conversación opcional de IA es un archivo Markdown legible en las carpetas que tú nombres. Las notas sin cambios se mantienen idénticas byte por byte al abrirse y cerrarse, y los identificadores estables sobreviven a movimientos y renombrados en Noura o Finder.',
					'Noura sigue usando SQLite para búsquedas rápidas de texto completo, estrictamente fuera de tu carpeta como caché desechable. Borra cada index.sqlite del disco y Noura reconstruye el mismo estado exacto desde tus archivos Markdown. Para proteger los archivos en reposo en tu equipo, Noura confía en el cifrado de disco completo del sistema operativo (FileVault, BitLocker o LUKS), mientras cifra cada byte en tu dispositivo con X-Wing HPKE y XChaCha20-Poly1305 antes de que la sincronización salga de tu máquina.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando carpetas Markdown junto a una nota abierta en el editor nativo en Rust',
					caption:
						'Cada nota, tarea, ficha de proyecto, entrada de calendario y transcripción en Noura vive como un archivo Markdown plano que puedes revisar con Git, VS Code o cualquier editor de texto.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'self-hosting-and-security-posture',
				heading: 'Facilidad de autoalojamiento, licencia MIT y postura de auditoría',
				paragraphs: [
					'Ambos proyectos publican el código fuente de su servidor, pero correr tu propio servidor de sincronización es muy distinto en la práctica. El servidor AGPL-3.0 de Notesnook es público, aunque el equipo marca el autoalojamiento como no soportado. Desplegarlo exige levantar un replica set de MongoDB junto con almacenamiento S3 o MinIO y varios servicios auxiliares, algo pesado para un VPS personal o servidor casero.',
					'El sync-server oficial de Noura tiene licencia MIT, está escrito en Rust y tiene soporte de primera clase. Arráncalo en un VPS de $5 sin URL de base de datos y guarda texto cifrado en un solo archivo SQLite embebido con una carpeta local de blobs. Cuando un equipo necesita varios nodos, el mismo binario cambia a PostgreSQL y cualquier bucket compatible con S3. Tanto la app de escritorio como el servidor usan licencia permisiva MIT, evitando restricciones copyleft si desarrollas plugins internos o alojas sincronización en tu empresa.',
					'En verificación de seguridad conviene ser directos sobre ambas herramientas. Notesnook usa primitivas criptográficas sólidas y código abierto, pero todavía no ha publicado una auditoría independiente de terceros. Noura es más reciente y está abierto a inspección directa bajo MIT, manteniendo las claves de descifrado en el llavero de credenciales del sistema operativo y sin enviar jamás texto en claro a sync-server.',
				],
			},
			{
				id: 'free-workflows-and-wasm-plugins',
				heading:
					'Listas de tareas, Tareas, Proyectos, Calendario y transcripción sin conexión sin muros de pago',
				paragraphs: [
					'El plan gratuito de Notesnook es generoso en cantidad de notas y dispositivos, pero varias funciones cotidianas de escritura y organización quedan detrás de Essential ($1.99/mes) o superior. Las cuentas gratuitas tienen un tope de 50 libretas, 50 etiquetas y 50 MB/mes en adjuntos, además de cobrar por listas de tareas marcables, esquemas, recuadros (callouts) y recordatorios recurrentes. Más allá de notas y recordatorios, Notesnook omite a propósito tableros de proyecto, calendarios y transcripción de audio.',
					'La app nativa en Rust y egui de Noura es gratuita e ilimitada sin conexión, sin topes de libretas ni etiquetas y sin cobros por casillas o recuadros. Más allá de archivos, búsqueda y editor Markdown visual, cada flujo corre como un plugin WebAssembly opcional en Wasmtime bajo el mismo límite de permisos disponible para plugins de terceros en Rust y TypeScript. Activa solo lo que necesites por carpeta en Ajustes > Complementos:',
				],
				bullets: [
					'Tareas ofrece vistas dedicadas de Hoy, Próximos 7 días, Todas y Mis listas con vencimientos, prioridades y enlaces directos a tus notas.',
					'Proyectos organiza el trabajo en varios pasos en vistas de Tablero, Lista y Archivos sobre la misma carpeta Markdown.',
					'Calendario muestra cuadrículas de mes, semana y día junto a tareas con fecha sin depender de integraciones externas.',
					'Dictado y Transcripción de reuniones capturan el micrófono o el audio del sistema completamente sin conexión en tu equipo y guardan transcripciones en Markdown directo en tu carpeta.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Plugin nativo de Tareas de Noura mostrando las vistas Hoy, Próximos 7 días, Todas y Mis listas dentro de la app de escritorio en Rust',
					caption:
						'Noura Tareas funciona como un plugin WebAssembly gratuito integrado con vistas nativas respaldadas por archivos Markdown planos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'zero-ai-vs-local-authorized-ai',
				heading: 'Cero IA frente a IA opcional y Orbs autorizados en local',
				paragraphs: [
					'Mucha gente elige Notesnook justamente porque rechaza pegar IA en la nube sobre notas cifradas. Ese escepticismo es sano: enviar notas privadas en silencio a un modelo remoto arruina el sentido del cifrado de extremo a extremo, y entregar tus archivos a máquinas virtuales de agentes alojados expone años de contexto personal a cierres o brechas del proveedor.',
					'Noura resuelve el mismo requisito de privacidad desde la modularidad. Primero, el plugin de IA es opcional y se activa o desactiva carpeta por carpeta. Si quieres un espacio Markdown cifrado estrictamente sin IA, deja el plugin apagado y nada en Noura se comunicará nunca con un modelo.',
					'Segundo, cuando sí quieres automatización, la autorización sobre el texto en claro se queda en tu equipo. Dictado y Transcripción de reuniones procesan el audio localmente sin ninguna llamada de red. Para el chat y los agentes persistentes (Orbs), puedes trabajar por completo sin conexión con modelos locales de Ollama, o conectar tus propias claves API (BYOK) o tu inicio de sesión de ChatGPT Plus/Pro.',
					'Un Orb es un archivo Markdown común con instrucciones que guarda memoria Markdown persistente en tu carpeta y corre bajo demanda, por horario o ante un evento del espacio (como terminar una transcripción de reunión). Los controles de permisos corren en el motor en Rust de Noura: los Grants firmados por dispositivo restringen qué carpetas, herramientas y servidores puede tocar un Orb, y la Regla de dos (Rule of Two) pausa llamadas salientes cada vez que una ejecución lee entrada externa no confiable. Los agentes externos también pueden trabajar mediante noura mcp local o directo en tu carpeta.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat de IA y Orbs de Noura trabajando directamente sobre archivos Markdown locales bajo permisos explícitos',
					caption:
						'El plugin de IA y los Orbs de Noura son opcionales por carpeta, corren en local con Ollama o BYOK y aplican Grants firmados más controles de la Regla de dos en Rust.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'pricing-and-platforms',
				heading: 'Precios 2026 y balance de plataformas',
				paragraphs: [
					'Los planes de pago de Notesnook son difíciles de igualar en precio si solo sincronizas notas entre móvil y escritorio. Essential cuesta $1.99/mes ($19.99/año) para quitar límites de libretas/etiquetas y desbloquear listas de tareas, recuadros y recordatorios recurrentes. Pro cuesta $6.99/mes ($69.99/año) con 10 GB/mes de cargas, bloqueo de app y temas; Believer cuesta $8.99/mes ($89.99/año).',
					'La app de escritorio de Noura es gratuita e ilimitada sin conexión bajo licencia MIT y sin cuenta, y autoalojar el servidor MIT cuesta $0 en licencias. La sincronización cifrada alojada empieza en Free ($0, 100 MB, 1 espacio, hasta 4 miembros), seguida de Standard ($4/mes anual o $5 mensual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual o $10 mensual, 10 GB, 10 espacios, hasta 20 miembros).',
					'La disponibilidad de plataformas es donde Notesnook mantiene una ventaja clara hoy. Notesnook ya cuenta con apps maduras en iOS, Android y Web junto a macOS, Windows y Linux. Noura ofrece apps rápidas nativas en Rust para macOS, Windows y Linux hoy, mientras los clientes de iOS y Android siguen en la hoja de ruta.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa lado a lado: Noura vs. Notesnook',
				paragraphs: [
					'Ambas aplicaciones priorizan el código abierto y el cifrado de extremo a extremo de conocimiento cero. Divergen en el almacenamiento en disco, la facilidad de autoalojamiento, el alcance de sus flujos, el soporte móvil y la IA local opcional.',
				],
				table: {
					headers: ['Criterio', 'Noura', 'Notesnook'],
					rows: [
						[
							'Licencia',
							'MIT (app de escritorio y servidor oficial de sincronización)',
							'GPL-3.0 (clientes) y AGPL-3.0 (servidor)',
						],
						[
							'Formato de almacenamiento local',
							'Archivos Markdown (.md) en una carpeta; caché SQLite externa desechable',
							'Base cifrada SQLite / WatermelonDB (Markdown + frontmatter vía exportación)',
						],
						[
							'Editores externos y Git',
							'Edición directa completa y diffs limpios en Git; preservación byte por byte',
							'Sin edición en vivo de carpetas .md; requiere exportación manual',
						],
						[
							'Cifrado y estado de auditoría',
							'Sincronización E2EE (X-Wing HPKE + XChaCha20-Poly1305); cifrado de disco del SO en local; código MIT',
							'E2EE de conocimiento cero (XChaCha20-Poly1305 + Argon2); Vault; sin auditoría independiente publicada aún',
						],
						[
							'Sincronización autoalojada',
							'Servidor MIT en Rust soportado en un archivo SQLite o PostgreSQL + S3',
							'Marcado como no soportado; requiere replica set de MongoDB + S3/MinIO',
						],
						[
							'Precios en 2026',
							'Escritorio gratuito ilimitado; E2EE alojado $0 Free (100 MB), $4/mes anual Standard (1 GB), $8/mes anual Plus (10 GB); $0 autoalojado',
							'Free $0 (50 libretas/etiquetas, 50 MB/mes); Essential $1.99/mes ($19.99/año); Pro $6.99/mes ($69.99/año); Believer $8.99/mes ($89.99/año)',
						],
						[
							'Listas, Tareas y Proyectos',
							'Casillas gratis, Tareas (Hoy, Próximos 7 días, Todas, Mis listas), Proyectos (Tablero, Lista, Archivos), Calendario',
							'Listas de tareas marcables, esquemas, recuadros y recordatorios recurrentes requieren Essential+; sin Proyectos ni Calendario',
						],
						[
							'Voz y transcripción',
							'Dictado y Transcripción de reuniones 100 % sin conexión a Markdown',
							'Sin función integrada',
						],
						[
							'IA y MCP',
							'Opcional por carpeta: Ollama local, BYOK, ChatGPT Plus/Pro, Orbs (Grants + Regla de dos), noura mcp local',
							'Postura explícita sin IA (sin funciones de IA ni MCP)',
						],
						[
							'Motor de escritorio',
							'Rust nativo + egui (arranque rápido, baja RAM)',
							'App de escritorio Electron / basada en web',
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
				id: 'which-one-fits',
				heading: 'Qué espacio cifrado encaja con tu configuración',
				paragraphs: [
					'Quédate en Notesnook si necesitas hoy apps maduras en iOS, Android y Web, prefieres una base local cifrada gestionada por la app con Vault y bloqueo propio, buscas un producto sin IA por política estricta o te basta la sincronización Essential de $19.99/año solo para notas.',
					'Elige Noura si quieres archivos Markdown planos en disco compatibles con Git, VS Code y la terminal, un servidor de sincronización MIT sencillo sobre SQLite o PostgreSQL, una app nativa en Rust para macOS, Windows y Linux con Tareas, Proyectos, Calendario y transcripción sin conexión gratis, y la libertad de usar agentes Orbs autorizados en local (o dejar la IA apagada por completo).',
					'Para probar Noura con tus notas de Notesnook, exporta tus libretas desde Notesnook como Markdown con frontmatter, coloca la carpeta en tu disco y ábrela directamente en Noura.',
				],
			},
		],
		takeaways: [
			'Notesnook cifra tus notas dentro de un almacén local SQLite/WatermelonDB y ofrece apps móviles maduras con postura estricta sin IA; Noura guarda archivos Markdown planos en una carpeta en disco con caché SQLite desechable.',
			'Notesnook marca su autoalojamiento como no soportado (exige replica sets de MongoDB y S3/MinIO) y cobra por listas de tareas marcables y recordatorios recurrentes desde Essential+; Noura entrega un servidor MIT soportado sobre SQLite/PostgreSQL y Tareas, Proyectos, Calendario y transcripción sin conexión gratis.',
			'En Noura la IA es opcional por carpeta: déjala apagada para un espacio cero IA, o usa Ollama local, BYOK y Orbs bajo Grants firmados, controles de la Regla de dos y noura mcp local.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Joplin',
				href: '/es/blog/noura-vs-joplin/',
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
				label: 'Aislar agentes de IA con la Regla de dos',
				href: '/es/blog/sandboxing-ai-agents-with-the-rule-of-two/',
			},
		],
		faqs: [
			{
				question: '¿Notesnook guarda archivos Markdown planos en el disco?',
				answer:
					'No. Notesnook guarda tus notas dentro de una base local cifrada SQLite/WatermelonDB gestionada por la aplicación. Puedes exportar a Markdown con frontmatter cuando quieras, mientras que Noura lee y escribe archivos .md comunes directo en tu carpeta sin exportar.',
			},
			{
				question: '¿Puedo usar Noura sin IA si tengo los mismos estándares de privacidad que con Notesnook?',
				answer:
					'Sí. El plugin de IA de Noura es opcional y se activa o apaga carpeta por carpeta en Ajustes > Complementos. Déjalo desactivado y Noura nunca enviará datos a un proveedor de IA. Dictado y Transcripción de reuniones también corren en local sin subidas a la nube, y si algún día activas IA puedes usar Ollama completamente sin conexión.',
			},
			{
				question: '¿Cómo se compara el autoalojamiento entre Noura y Notesnook?',
				answer:
					'El servidor AGPL-3.0 de Notesnook es código abierto, pero el equipo marca el autoalojamiento como no soportado y exige un replica set de MongoDB más S3 o MinIO. El sync-server oficial MIT de Noura es un único binario en Rust que arranca directo sobre SQLite en un VPS de $5 o escala a PostgreSQL y S3.',
			},
			{
				question: '¿Qué funciones son de pago en Notesnook Free frente a Noura?',
				answer:
					'Notesnook Free ofrece notas y dispositivos ilimitados con sincronización, pero limita a 50 libretas, 50 etiquetas y 50 MB/mes en adjuntos, y exige Essential ($1.99/mes o $19.99/año) para listas de tareas marcables, esquemas, recuadros y recordatorios recurrentes. La app MIT de Noura no tiene límites de libretas, etiquetas ni casillas sin conexión, e incluye Tareas, Proyectos, Calendario y transcripción sin conexión gratis.',
			},
			{
				question: '¿Puedo mover mis notas de Notesnook a Noura?',
				answer:
					'Sí. El plan gratuito de Notesnook admite exportación completa a Markdown con frontmatter YAML. Exporta tus notas a una carpeta local y ábrela directamente en Noura en macOS, Windows o Linux.',
			},
		],
	},
};
