import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-upnote',
		title:
			'Noura vs. UpNote: Plain Markdown Files, E2EE Sync, and Orbs Beyond Firebase HTML Notes',
		metaTitle: 'Noura vs. UpNote: Plain Markdown, E2EE & Orbs | Noura',
		description:
			'Compare Noura and UpNote on plain Markdown files vs. Firebase HTML storage, E2EE vs. passcode lock, 1 MB note caps, MIT open source, Calendar, and Orbs agents.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'UpNote won over thousands of former Evernote users with a clean three-pane interface, native mobile apps, and $1.99/mo or $39.99 lifetime pricing. The trade-off sits underneath: closed-source HTML storage on Google Firebase, no end-to-end encryption, a 1 MB per-note limit, and paywalled Markdown export. Noura stores everything as plain Markdown files in one local folder, ships MIT open source in native Rust, adds zero-knowledge E2EE sync, and includes built-in Tasks, Projects, Calendar, offline transcription, and Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-upnote.webp',
			alt: 'Noura vs. UpNote comparison graphic showing the Noura and UpNote app icons side by side',
			caption:
				'UpNote offers a fast Evernote-style notebook app synced over Google Firebase. Noura keeps notes, tasks, projects, calendar entries, transcripts, and agent memory as plain Markdown files on disk.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'upnote-strengths-and-firebase-limits',
				heading:
					'Why people like UpNote, and the hidden limits of Firebase HTML storage',
				paragraphs: [
					'UpNote earned its following by doing one familiar thing well: a tidy, responsive three-pane notebook app that feels like classic Evernote without the bloat or steep subscription price. Nested notebooks, tags, templates, collapsible sections, inline tables, and typewriter mode all work smoothly. UpNote also runs across macOS, Windows, and Linux (on Electron) alongside native Swift iOS and Kotlin Android apps, and its free tier lets you sync up to 50 notes across unlimited devices.',
					'Pricing is a major draw too. Upgrading to Premium costs $1.99/mo or a $39.99 one-time lifetime purchase, which is hard to beat if you want cheap multi-device cloud notebooks (Windows and Linux users do have to complete that purchase through the iOS, Android, or macOS app first, and there is no web app).',
					'The catch is how your notes are stored and constrained. UpNote is closed source and saves notes internally in a proprietary HTML format synced through Google Firebase. There are no plain .md files on your drive for Git, VS Code, or local search tools to read. On the free tier, Markdown import and export (along with tables, attachments, and note locking) are locked behind Premium. Because of Firebase document ceilings, every individual note is capped at 1 MB (roughly 300,000 characters including hidden HTML markup) and every file attachment must stay under 20 MB.',
				],
				figure: {
					src: '/blog/apps/upnote.webp',
					alt: 'UpNote three-pane macOS interface showing the Notebooks and Tags sidebar, Travel note list, and an open note with a mountain photo and table',
					caption:
						'UpNote on macOS with its three-pane layout: notebooks and tags on the left, the Travel note list in the middle, and a rich note with photo and table on the right.',
					width: 1252,
					height: 811,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading:
					'Plain Markdown files in one local folder vs. proprietary Firebase HTML',
				paragraphs: [
					'Noura puts every note, task, project brief, calendar entry, meeting transcript, and AI conversation in one ordinary folder on your drive as plain .md files. You never pay to export your own writing, and you never run an export step to open a file in another editor.',
					'Because your folder is the canonical source of truth, Git, rsync, VS Code, Neovim, and local scripts read and edit your workspace directly on disk. Unchanged files stay byte-for-byte identical through open, display, and close, and stable object IDs survive moves and renames across folders.',
					'Noura uses SQLite strictly outside the workspace folder as a disposable search index. Delete every index.sqlite file on your computer and Noura rebuilds the exact same workspace state from your Markdown files. There is also no 50-note free cap and no 1 MB Firebase HTML document ceiling holding back long research notes or meeting logs.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every note, task, project doc, calendar item, and transcript in Noura is a standard Markdown file inside a folder you own.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-and-open-source',
				heading:
					'Zero-knowledge E2EE and MIT open source vs. Firebase encryption and passcode lock',
				paragraphs: [
					'UpNote encrypts sync traffic over HTTPS and relies on Google Firebase server-side encryption at rest, which means UpNote’s servers and developers retain technical access to stored note content. UpNote explicitly does not offer end-to-end encryption. Its notebook and note lock feature is a local passcode gate on your device, helpful if someone picks up your laptop, yet it does not encrypt what sits on Firebase.',
					'Noura encrypts synced workspace bytes on your device before upload so the sync server handles only ciphertext. Both the native Rust desktop app (built with egui via eframe rather than Electron) and the official sync server are open source under the MIT license. Anyone can inspect the code that reads their files or verifies their encryption.',
					'Using Noura offline on macOS, Windows, and Linux is free and unlimited forever with no account required. If you want hosted zero-knowledge E2EE sync, Noura offers Free ($0, 100 MB, 1 workspace, up to 4 members, 5 MB max file), Standard ($4/mo billed yearly or $5 monthly, 1 GB, up to 20 members, 5 MB max file), and Plus ($8/mo yearly or $10 monthly, 10 GB, 10 workspaces, up to 20 members, 200 MB max file). If you prefer never to pay for hosted sync, run the MIT sync server yourself on SQLite or PostgreSQL at zero license cost.',
				],
			},
			{
				id: 'calendar-tasks-transcription-and-plugins',
				heading:
					'Tasks, Projects, Calendar, offline transcription, and sandboxed WebAssembly plugins',
				paragraphs: [
					'UpNote gives you a lightweight Todo filter across checkboxes in your notes, then stops at note-taking. Calendar grids, project boards, offline voice dictation, meeting transcription, a plugin runtime, and a public API are all outside its scope.',
					'Noura keeps files, full-text search, the WYSIWYG Markdown editor, and the local speech kernel inside a compact native Rust core, then ships every workflow beyond notes as an optional, replaceable WebAssembly plugin running in Wasmtime on the same capability boundary available to third-party Rust and TypeScript developers. Turn on only what each folder needs in Settings > Plugins:',
				],
				bullets: [
					'Calendar renders interactive month, week, and day grids alongside dated tasks right inside your Markdown folder.',
					'Tasks provides Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links back to notes.',
					'Projects organizes multi-step work across Board, List, and Files views backed by the same plain files.',
					'Dictation and Meeting Transcription capture microphone or system audio locally offline and save clean Markdown transcripts straight to disk with no cloud upload.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura desktop app showing the native Calendar plugin grid linked to local workspace files',
					caption:
						'Noura Calendar runs as a first-party WebAssembly plugin, rendering month, week, and day views directly from plain files in your folder.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-and-local-mcp',
				heading:
					'Long-running Markdown agents (Orbs) and local MCP vs. a closed note silo',
				paragraphs: [
					'Because UpNote stores notes inside Firebase HTML with no public API and no MCP integration, connecting modern AI workflows or coding agents to your UpNote library means manually copying text out or running periodic Markdown exports on a paid plan.',
					'Noura brings AI straight into your local Markdown folder through built-in chat, local noura mcp, and Orbs. An Orb is a long-running agent described in a plain Markdown file. It stores its persistent memory as Markdown right next to your notes and runs on demand, on a schedule, or when a workspace event fires (for example, turning a finished meeting transcript into assigned tasks and an updated project brief).',
					'Safety checks run in the Rust runtime instead of relying on prompt wording. Each Orb operates under signed per-device Grants limiting which folders, tools, and network hosts it can use. Whenever a run reads untrusted input from the web, a shared edit, or a tool response, Noura enforces the Rule of Two and pauses outbound calls before local text can leave your machine. Orbs support BYOK API keys, ChatGPT Plus/Pro sign-in, and local Ollama models, while external tools like Claude Code and Cursor work on the same folder over local noura mcp or directly on disk.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura Orbs keep persistent memory in plain Markdown and execute scheduled or event-driven work under signed Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. UpNote',
				paragraphs: [
					'UpNote optimizes for inexpensive multi-device rich notebooks including iOS and Android today. Noura optimizes for plain Markdown ownership, MIT open-source Rust speed, zero-knowledge E2EE, modular plugins, and built-in agents.',
				],
				table: {
					headers: ['Capability', 'Noura', 'UpNote'],
					rows: [
						[
							'License & source',
							'MIT open source (desktop app and sync server)',
							'Closed source, proprietary app',
						],
						[
							'Desktop runtime',
							'Native Rust + egui binary (macOS, Windows, Linux)',
							'Electron on macOS, Windows, and Linux',
						],
						[
							'Storage format',
							'Plain Markdown (.md) files in one local folder; disposable SQLite cache',
							'Proprietary HTML synced on Google Firebase (no live .md folder on disk)',
						],
						[
							'Note & file size limits',
							'No offline note count or 1 MB note cap; hosted E2EE up to 5 MB (Free/Standard) or 200 MB (Plus) per file',
							'Free tier capped at 50 notes; 1 MB max per note (~300,000 chars incl. HTML); <20 MB per attachment',
						],
						[
							'Encryption & sync',
							'Zero-knowledge E2EE hosted sync or MIT self-hosted server (SQLite/PostgreSQL)',
							'HTTPS in transit + Firebase encryption at rest; no E2EE (local passcode lock only)',
						],
						[
							'2026 pricing',
							'Free unlimited desktop; hosted E2EE $0 Free (100 MB), $4/mo yr Standard (1 GB), $8/mo yr Plus (10 GB); $0 self-host',
							'Free $0 (50 notes, unlimited devices, no Markdown import/export); Premium $1.99/mo or $39.99 lifetime',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in optional Wasm plugins: Tasks, Projects (Board/List/Files), Calendar',
							'Basic Todo checkbox filter across notes; no Calendar view or Project boards',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription straight to Markdown',
							'None built in',
						],
						[
							'Plugins & public API',
							'Sandboxed WebAssembly plugins (Rust or TypeScript SDK) + local noura mcp',
							'No plugin runtime and no public API',
						],
						[
							'AI & long-running agents',
							'Built-in AI chat, local noura mcp, and Orbs (Markdown memory, schedules/events, Grants, Rule of Two; BYOK, ChatGPT Plus/Pro, Ollama)',
							'None built in',
						],
						[
							'Platforms',
							'Native macOS, Windows, and Linux (iOS & Android on roadmap)',
							'macOS, Windows, Linux (Electron) + native Swift iOS and Kotlin Android; no web app',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which app fits your workflow',
				paragraphs: [
					'Stay with UpNote if you need native Swift iOS and Kotlin Android apps right now, prefer a classic Evernote-style three-pane notebook layout, want a $39.99 lifetime cloud sync option, and are comfortable with Firebase server-side encryption and the 1 MB note / 20 MB attachment caps.',
					'Choose Noura if you want plain Markdown files on disk with free Markdown access (no paywalled export and no 50-note limit), real zero-knowledge end-to-end encryption with MIT self-hosting, native Rust desktop performance instead of Electron, built-in Tasks, Projects, Calendar, and offline meeting transcription, and long-running Orbs agents plus local MCP on your own folder.',
					'If you already have UpNote Premium, export your notebooks to Markdown (UpNote writes .md files alongside a Files subfolder for attachments), place that folder on your drive, and open it directly in Noura on macOS, Windows, or Linux.',
				],
			},
		],
		takeaways: [
			'UpNote stores notes as proprietary HTML on Google Firebase with a 1 MB per-note cap, <20 MB attachment limit, and paywalled Markdown import/export; Noura stores every note, task, project, calendar entry, and transcript as plain .md files in one local folder.',
			'UpNote is closed source on Electron with no end-to-end encryption (local passcode lock only); Noura is MIT open source in native Rust with zero-knowledge E2EE hosted sync and $0 self-hosting.',
			'UpNote ships native iOS and Android apps today at $1.99/mo or $39.99 lifetime, whereas Noura focuses on native macOS, Windows, and Linux right now with built-in Tasks, Projects, Calendar, offline transcription, sandboxed Wasm plugins, local MCP, and Orbs agents.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Joplin',
				href: '/blog/noura-vs-joplin/',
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
				label: 'Free offline meeting transcription',
				href: '/blog/free-offline-meeting-transcription-macos-windows-linux/',
			},
		],
		faqs: [
			{
				question: 'Does UpNote offer end-to-end encryption?',
				answer:
					'No. UpNote protects sync with HTTPS in transit and Google Firebase server-side encryption at rest, which means developers hold technical access to synced data. UpNote’s lock feature is a local passcode on your device. Noura encrypts synced bytes on your device before upload so the sync server only sees ciphertext.',
			},
			{
				question: 'Does UpNote store plain Markdown files on disk like Noura?',
				answer:
					'No. UpNote stores notes in a proprietary HTML format synced through Google Firebase, and Markdown import and export require a Premium subscription. Noura stores every note, task, project, calendar item, and transcript as plain .md files inside a local folder you control.',
			},
			{
				question: 'What are UpNote’s free tier and file size limits?',
				answer:
					'UpNote’s free plan allows unlimited device sync but stops at 50 notes total and locks Markdown import/export, tables, attachments, and note locking behind Premium ($1.99/mo or $39.99 lifetime). Every UpNote note is also capped at 1 MB (~300,000 characters including HTML markup) and every attachment must be under 20 MB.',
			},
			{
				question: 'Can I migrate my UpNote notebooks into Noura?',
				answer:
					'Yes. On UpNote Premium, export your notebooks to Markdown, which creates .md files alongside a Files folder for images and attachments. Copy that folder onto your computer and open it directly in Noura on macOS, Windows, or Linux.',
			},
			{
				question: 'Does Noura have mobile apps like UpNote?',
				answer:
					'Not yet. UpNote already ships native Swift iOS and Kotlin Android apps (with no web app). Noura currently runs natively in Rust on macOS, Windows, and Linux, with iOS and Android clients planned on the roadmap.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-upnote',
		title:
			'Noura vs UpNote : fichiers Markdown, chiffrement E2EE et Orbs hors du HTML sur Firebase',
		metaTitle: 'Noura vs UpNote : Markdown local, E2EE et Orbs | Noura',
		description:
			'Comparez Noura et UpNote : fichiers Markdown contre HTML Firebase, E2EE contre code local, limite de 1 Mo par note, licence MIT, Calendrier et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'UpNote a séduit des milliers d’anciens utilisateurs d’Evernote avec une interface claire en trois colonnes, des applications mobiles natives et un tarif de 1,99 $/mois ou 39,99 $ à vie. Le revers se cache sous la surface : stockage HTML propriétaire sur Google Firebase, aucun chiffrement de bout en bout, plafond de 1 Mo par note et export Markdown payant. Noura range tout en fichiers Markdown ordinaires dans un dossier local, en Rust natif sous licence MIT, avec synchro E2EE zéro-connaissance, Tâches, Projets, Calendrier, transcription hors ligne et agents Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-upnote.webp',
			alt: 'Visuel comparatif Noura et UpNote présentant les icônes des deux applications côte à côte',
			caption:
				'UpNote propose un carnet rapide façon Evernote synchronisé sur Google Firebase. Noura garde notes, tâches, projets, calendrier, transcriptions et mémoire d’agents en fichiers Markdown sur disque.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'upnote-strengths-and-firebase-limits',
				heading:
					'Pourquoi UpNote plaît, et les limites cachées du stockage HTML sur Firebase',
				paragraphs: [
					'UpNote a gagné son public grâce à une proposition simple : un carnet réactif en trois colonnes qui rappelle Evernote sans sa lourdeur ni ses tarifs élevés. Carnets imbriqués, étiquettes, modèles, sections pliables, tableaux et mode machine à écrire fonctionnent sans accroc. UpNote tourne sur macOS, Windows et Linux (via Electron) ainsi que sur des applications mobiles natives en Swift sur iOS et Kotlin sur Android, et son forfait gratuit synchronise jusqu’à 50 notes sur un nombre illimité d’appareils.',
					'Le prix joue aussi beaucoup. Passer à Premium coûte 1,99 $/mois ou 39,99 $ en achat unique à vie, un tarif rare pour un carnet multi-appareils synchronisé (les utilisateurs Windows et Linux doivent toutefois passer par l’application iOS, Android ou macOS pour acheter Premium, et aucune version web n’existe).',
					'La contrepartie tient au stockage et à ses plafonds techniques. UpNote est à code fermé et enregistre vos notes dans un format HTML propriétaire synchronisé sur Google Firebase. Aucun dossier de fichiers .md n’existe sur disque pour Git, VS Code ou un outil local. En version gratuite, l’import et l’export Markdown (comme les tableaux, pièces jointes et le verrouillage) restent réservés à Premium. À cause des limites de Firebase, chaque note plafonne à 1 Mo (environ 300 000 caractères en comptant le balisage HTML interne) et chaque pièce jointe doit rester sous les 20 Mo.',
				],
				figure: {
					src: '/blog/apps/upnote.webp',
					alt: 'Interface macOS d’UpNote en trois colonnes montrant la barre des carnets et étiquettes, la liste des notes Travel et une note ouverte avec photo de montagne et tableau',
					caption:
						'UpNote sur macOS avec sa présentation en trois colonnes : carnets et étiquettes à gauche, liste de notes Travel au centre et note enrichie avec photo et tableau à droite.',
					width: 1252,
					height: 811,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading:
					'De vrais fichiers Markdown dans un dossier local contre du HTML propriétaire sur Firebase',
				paragraphs: [
					'Noura enregistre chaque note, tâche, fiche de projet, événement de calendrier, transcription de réunion et conversation IA en fichiers .md ordinaires dans un dossier qui vous appartient. Vous ne payez jamais pour exporter vos propres écrits et aucune conversion n’est nécessaire pour ouvrir un fichier ailleurs.',
					'Comme le dossier sur disque fait foi, Git, rsync, VS Code, Neovim et vos scripts locaux lisent et éditent directement votre espace. Les fichiers inchangés restent identiques octet pour octet à l’ouverture et à la fermeture, et des identifiants stables survivent aux déplacements et renommages.',
					'Noura emploie SQLite strictement en dehors du dossier de travail comme index de recherche jetable. Supprimez chaque fichier index.sqlite sur votre ordinateur et Noura reconstruit exactement le même état à partir de vos fichiers Markdown. Il n’y a ni plafond gratuit de 50 notes ni limite Firebase de 1 Mo pour freiner vos longs dossiers de recherche ou journaux de réunion.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque note, tâche, fiche de projet, entrée de calendrier et transcription dans Noura est un fichier Markdown ordinaire dans un dossier à vous.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-and-open-source',
				heading:
					'Chiffrement E2EE zéro-connaissance et licence MIT face à Firebase et au code local',
				paragraphs: [
					'UpNote protège les échanges par HTTPS et s’appuie sur le chiffrement côté serveur de Google Firebase au repos, ce qui signifie que les serveurs et les développeurs conservent la capacité technique d’accéder au contenu stocké. UpNote précise ne pas proposer de chiffrement de bout en bout. Le verrouillage de carnets et de notes agit uniquement comme un code d’accès local sur l’appareil, sans chiffrer ce qui réside sur Firebase.',
					'Noura chiffre les octets synchronisés sur votre appareil avant l’envoi, de sorte que le serveur ne manipule que des données chiffrées. L’application de bureau native en Rust (bâtie avec egui via eframe plutôt qu’Electron) et le serveur de synchronisation officiel sont tous deux publiés sous licence MIT. Chacun peut lire et vérifier le code qui touche ses fichiers et son chiffrement.',
					'Hors ligne sur macOS, Windows et Linux, Noura est gratuit et illimité pour toujours sans création de compte. Pour la synchronisation E2EE hébergée, Noura propose Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres, fichiers jusqu’à 5 Mo), Standard (4 $/mois en annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres, fichiers jusqu’à 5 Mo) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres, fichiers jusqu’à 200 Mo). Si vous préférez ne rien payer pour la synchro, auto-hébergez le serveur officiel MIT sur SQLite ou PostgreSQL gratuitement.',
				],
			},
			{
				id: 'calendar-tasks-transcription-and-plugins',
				heading:
					'Tâches, Projets, Calendrier, transcription hors ligne et extensions WebAssembly isolées',
				paragraphs: [
					'UpNote offre un filtre Todo pratique sur les cases à cocher de vos notes, puis s’arrête à la prise de notes. Les vues Calendrier, tableaux de projet, la dictée vocale, la transcription de réunions, les extensions et une API publique restent absents.',
					'Noura regroupe les fichiers, la recherche plein texte, l’éditeur Markdown visuel et le moteur vocal local dans un noyau Rust compact, puis fournit chaque module supplémentaire comme extension WebAssembly optionnelle et remplaçable dans Wasmtime, sur la même frontière de permissions que les extensions tierces écrites en Rust ou TypeScript. Activez uniquement ce qui sert dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Calendrier affiche des grilles interactives mois, semaine et jour avec vos tâches datées directement depuis votre dossier Markdown.',
					'Tâches propose les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Toutes (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets structure le travail en vues Tableau (Board), Liste (List) et Fichiers (Files) adossées aux mêmes fichiers ordinaires.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système hors ligne sur votre ordinateur et écrivent une transcription Markdown propre sur disque, sans envoi vers un nuage.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Application de bureau Noura affichant la grille native de l’extension Calendrier liée aux fichiers locaux',
					caption:
						'Noura Calendrier tourne comme extension WebAssembly intégrée et affiche mois, semaine et jour à partir de fichiers ordinaires dans votre dossier.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-and-local-mcp',
				heading:
					'Des agents Markdown durables (Orbs) et un serveur MCP local face à un silo fermé',
				paragraphs: [
					'Comme UpNote conserve vos notes en HTML sur Firebase sans API publique ni prise en charge MCP, relier des agents IA ou un éditeur de code à vos notes oblige à copier du texte à la main ou à lancer des exports Markdown réguliers avec un abonnement payant.',
					'Noura intègre l’IA directement dans votre dossier Markdown avec le chat intégré, noura mcp en local et les Orbs. Un Orb est un agent persistant écrit dans un fichier Markdown ordinaire. Il enregistre sa mémoire à long terme en Markdown à côté de vos notes et se déclenche à la demande, selon un horaire ou sur un événement du dossier (par exemple transformer une transcription de réunion fraîchement terminée en tâches et mettre à jour une fiche projet).',
					'Les vérifications de sécurité tournent dans le moteur Rust plutôt que de s’en remettre à la formulation d’un prompt. Chaque Orb obéit à des autorisations signées par appareil (Grants) limitant ses dossiers, ses outils et ses hôtes réseau. Dès qu’une exécution lit une entrée externe non fiable (web, édition partagée ou retour d’outil), Noura applique la règle de deux (Rule of Two) et suspend tout appel sortant avant qu’un texte local ne quitte votre poste. Les Orbs fonctionnent avec vos clés API (BYOK), une connexion ChatGPT Plus/Pro ou Ollama en local, et des outils comme Claude Code ou Cursor travaillent sur le même dossier via noura mcp ou directement sur disque.',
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
				heading: 'Comparatif côte à côte : Noura vs UpNote',
				paragraphs: [
					'UpNote vise des carnets riches peu coûteux disponibles sur iOS et Android dès aujourd’hui. Noura mise sur de vrais fichiers Markdown, la vitesse native de Rust sous licence MIT, le chiffrement E2EE, les extensions modulaires et les agents intégrés.',
				],
				table: {
					headers: ['Critère', 'Noura', 'UpNote'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT libre (application de bureau et serveur de synchro)',
							'Code fermé, application propriétaire',
						],
						[
							'Moteur de bureau',
							'Binaire natif Rust + egui (macOS, Windows, Linux)',
							'Electron sur macOS, Windows et Linux',
						],
						[
							'Format de stockage',
							'Fichiers Markdown (.md) dans un dossier local ; cache SQLite jetable',
							'HTML propriétaire synchronisé sur Google Firebase (pas de dossier .md sur disque)',
						],
						[
							'Limites de taille et de notes',
							'Aucune limite de notes ni de 1 Mo hors ligne ; E2EE hébergée jusqu’à 5 Mo (Gratuit/Standard) ou 200 Mo (Plus) par fichier',
							'Forfait gratuit plafonné à 50 notes ; 1 Mo max par note (~300 000 caractères HTML inclus) ; <20 Mo par pièce jointe',
						],
						[
							'Chiffrement et synchro',
							'Synchro E2EE zéro-connaissance hébergée ou serveur MIT auto-hébergé (SQLite/PostgreSQL)',
							'HTTPS en transit + chiffrement Firebase au repos ; pas de E2EE (code local uniquement)',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité ; E2EE hébergée dès 0 $ (100 Mo), 4 $/mois an Standard (1 Go), 8 $/mois an Plus (10 Go) ; 0 $ auto-hébergé',
							'Gratuit 0 $ (50 notes, appareils illimités, pas d’import/export Markdown) ; Premium 1,99 $/mois ou 39,99 $ à vie',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm optionnelles intégrées : Tâches, Projets (Tableau/Liste/Fichiers), Calendrier',
							'Filtre Todo basique sur les cases à cocher ; pas de vue Calendrier ni de tableaux Projets',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées vers Markdown',
							'Aucune fonction intégrée',
						],
						[
							'Extensions et API publique',
							'Extensions WebAssembly isolées (SDK Rust ou TypeScript) + noura mcp local',
							'Aucun moteur d’extensions et aucune API publique',
						],
						[
							'IA et agents durables',
							'Chat IA intégré, noura mcp local et Orbs (mémoire Markdown, horaires/événements, Grants, règle de deux ; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Aucune fonction intégrée',
						],
						[
							'Plateformes',
							'macOS, Windows et Linux natifs (iOS et Android sur la feuille de route)',
							'macOS, Windows, Linux (Electron) + iOS Swift et Android Kotlin natifs ; pas d’app web',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon de travailler',
				paragraphs: [
					'Gardez UpNote si vous avez besoin d’applications natives Swift sur iOS et Kotlin sur Android dès aujourd’hui, appréciez la disposition classique en trois colonnes façon Evernote, souhaitez une licence cloud à vie à 39,99 $ et acceptez le chiffrement côté serveur de Firebase ainsi que les plafonds de 1 Mo par note et 20 Mo par pièce jointe.',
					'Choisissez Noura si vous voulez de vrais fichiers Markdown sur disque sans export payant ni plafond de 50 notes, un vrai chiffrement de bout en bout avec auto-hébergement MIT possible, une application de bureau native en Rust plutôt qu’Electron, Tâches, Projets, Calendrier et la transcription hors ligne intégrés, ainsi que des agents Orbs et un serveur MCP local directement sur votre dossier.',
					'Si vous avez déjà UpNote Premium, exportez vos carnets en Markdown (UpNote génère des fichiers .md accompagnés d’un sous-dossier Files pour les pièces jointes), copiez ce dossier sur votre disque et ouvrez-le directement dans Noura sur macOS, Windows ou Linux.',
				],
			},
		],
		takeaways: [
			'UpNote stocke vos notes en HTML propriétaire sur Google Firebase avec une limite de 1 Mo par note, <20 Mo par pièce jointe et un import/export Markdown payant ; Noura enregistre notes, tâches, projets, calendrier et transcriptions en fichiers .md ordinaires dans un dossier local.',
			'UpNote est fermé, tourne sur Electron et n’offre pas de chiffrement de bout en bout (code d’accès local seulement) ; Noura est libre sous licence MIT en Rust natif, avec synchro E2EE hébergée et auto-hébergement gratuit.',
			'UpNote propose déjà des applications mobiles natives iOS et Android à 1,99 $/mois ou 39,99 $ à vie, tandis que Noura couvre macOS, Windows et Linux natifs dès maintenant avec Tâches, Projets, Calendrier, transcription hors ligne, extensions Wasm, MCP local et agents Orbs.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Joplin',
				href: '/fr/blog/noura-vs-joplin/',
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
				label: 'Transcription de réunions hors ligne gratuite',
				href: '/fr/blog/free-offline-meeting-transcription-macos-windows-linux/',
			},
		],
		faqs: [
			{
				question: 'UpNote propose-t-il le chiffrement de bout en bout ?',
				answer:
					'Non. UpNote protège la synchronisation par HTTPS en transit et par le chiffrement côté serveur de Google Firebase au repos, ce qui laisse aux serveurs la capacité technique d’accéder aux données. Le verrouillage intégré d’UpNote reste un code d’accès local sur l’appareil. Noura chiffre les octets sur votre appareil avant l’envoi afin que le serveur ne voie que du texte chiffré.',
			},
			{
				question:
					'UpNote enregistre-t-il de vrais fichiers Markdown sur disque comme Noura ?',
				answer:
					'Non. UpNote stocke vos notes au format HTML propriétaire synchronisé sur Google Firebase, et l’import comme l’export Markdown exigent un abonnement Premium. Noura enregistre chaque note, tâche, projet, entrée de calendrier et transcription en fichiers .md ordinaires dans un dossier local qui vous appartient.',
			},
			{
				question:
					'Quelles sont les limites du forfait gratuit et de la taille des notes sur UpNote ?',
				answer:
					'Le forfait gratuit d’UpNote autorise la synchronisation sur un nombre illimité d’appareils, mais s’arrête à 50 notes au total et réserve l’import/export Markdown, les tableaux, les pièces jointes et le verrouillage à Premium (1,99 $/mois ou 39,99 $ à vie). Chaque note UpNote plafonne aussi à 1 Mo (environ 300 000 caractères HTML compris) et chaque pièce jointe doit rester sous les 20 Mo.',
			},
			{
				question: 'Puis-je transférer mes carnets UpNote vers Noura ?',
				answer:
					'Oui. Depuis UpNote Premium, exportez vos carnets en Markdown : UpNote crée des fichiers .md accompagnés d’un sous-dossier Files pour les images et pièces jointes. Placez ce dossier sur votre ordinateur et ouvrez-le directement dans Noura sur macOS, Windows ou Linux.',
			},
			{
				question: 'Noura propose-t-il déjà des applications mobiles comme UpNote ?',
				answer:
					'Pas encore. UpNote dispose déjà d’applications natives Swift sur iOS et Kotlin sur Android (sans application web). Noura fonctionne aujourd’hui nativement en Rust sur macOS, Windows et Linux, et les applications iOS et Android suivent sur la feuille de route.',
			},
		],
	},
	es: {
		slug: 'noura-vs-upnote',
		title:
			'Noura vs. UpNote: archivos Markdown planos, cifrado E2EE y Orbs fuera del HTML en Firebase',
		metaTitle: 'Noura vs. UpNote: Markdown plano, E2EE y Orbs | Noura',
		description:
			'Compara Noura y UpNote: archivos Markdown planos frente a HTML en Firebase, E2EE frente a bloqueo por código, límite de 1 MB por nota, licencia MIT, Calendario y Orbs.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'UpNote conquistó a miles de antiguos usuarios de Evernote con su interfaz limpia de tres paneles, apps móviles nativas y un precio de $1.99/mes o $39.99 de por vida. La contrapartida está debajo: almacenamiento HTML de código cerrado en Google Firebase, sin cifrado de extremo a extremo, límite de 1 MB por nota y exportación a Markdown de pago. Noura guarda todo como archivos Markdown planos en una carpeta local, es código abierto MIT en Rust nativo, suma sincronización E2EE de conocimiento cero e incluye Tareas, Proyectos, Calendario, transcripción sin conexión y agentes Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-upnote.webp',
			alt: 'Gráfico comparativo de Noura y UpNote con los íconos de ambas aplicaciones lado a lado',
			caption:
				'UpNote ofrece una app rápida de libretas estilo Evernote sincronizada con Google Firebase. Noura guarda notas, tareas, proyectos, calendario, transcripciones y memoria de agentes como archivos Markdown en disco.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'upnote-strengths-and-firebase-limits',
				heading:
					'Por qué gusta UpNote y los límites ocultos del almacenamiento HTML en Firebase',
				paragraphs: [
					'UpNote se ganó su público haciendo bien una cosa familiar: una app de libretas de tres paneles ordenada y rápida que recuerda al Evernote clásico sin pesadez ni suscripciones caras. Libretas anidadas, etiquetas, plantillas, secciones plegables, tablas en línea y modo máquina de escribir funcionan sin tropiezos. También corre en macOS, Windows y Linux (sobre Electron) junto con apps móviles nativas en Swift para iOS y Kotlin para Android, y su plan gratuito sincroniza hasta 50 notas en dispositivos ilimitados.',
					'El precio también pesa mucho. Subir a Premium cuesta $1.99/mes o un pago único de $39.99 de por vida, difícil de igualar si buscas libretas baratas en la nube para varios equipos (quienes usan Windows y Linux deben completar primero la compra desde la app de iOS, Android o macOS, y no existe versión web).',
					'La trampa está en cómo se guardan y limitan tus notas. UpNote es de código cerrado y almacena las notas en un formato HTML propietario sincronizado por Google Firebase. No hay archivos .md en tu disco que Git, VS Code o herramientas locales puedan leer. En el plan gratuito, la importación y exportación Markdown (junto con tablas, adjuntos y bloqueo de notas) requieren Premium. Debido a los topes de documentos de Firebase, cada nota tiene un límite máximo de 1 MB (unos 300,000 caracteres contando el marcado HTML oculto) y cada archivo adjunto debe pesar menos de 20 MB.',
				],
				figure: {
					src: '/blog/apps/upnote.webp',
					alt: 'Interfaz de tres paneles de UpNote en macOS mostrando la barra lateral de Libretas y Etiquetas, la lista de notas Travel y una nota abierta con foto de montaña y tabla',
					caption:
						'UpNote en macOS con su diseño de tres paneles: libretas y etiquetas a la izquierda, la lista Travel al centro y una nota enriquecida con foto y tabla a la derecha.',
					width: 1252,
					height: 811,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading:
					'Archivos Markdown planos en una carpeta local frente a HTML propietario en Firebase',
				paragraphs: [
					'Noura coloca cada nota, tarea, ficha de proyecto, entrada de calendario, transcripción de reunión y conversación de IA dentro de una carpeta común en tu disco como archivos .md planos. Nunca pagas para exportar tus propios textos ni necesitas convertir archivos para abrirlos en otro editor.',
					'Como tu carpeta es la fuente principal, Git, rsync, VS Code, Neovim y scripts locales leen y editan tu espacio directo en disco. Los archivos sin cambios se mantienen idénticos byte por byte al abrirse, mostrarse y cerrarse, y los identificadores estables sobreviven a movimientos y renombrados entre carpetas.',
					'Noura usa SQLite estrictamente fuera de la carpeta de trabajo como índice de búsqueda desechable. Borra cada index.sqlite del equipo y Noura reconstruye el mismo estado exacto desde tus archivos Markdown. Tampoco existe un límite gratuito de 50 notas ni un techo de 1 MB de HTML en Firebase que corte notas largas de investigación o bitácoras de reuniones.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando carpetas Markdown junto a una nota abierta en el editor nativo en Rust',
					caption:
						'Cada nota, tarea, documento de proyecto, evento de calendario y transcripción en Noura es un archivo Markdown estándar dentro de una carpeta tuya.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-and-open-source',
				heading:
					'Cifrado E2EE de conocimiento cero y código abierto MIT frente a Firebase y bloqueo por código',
				paragraphs: [
					'UpNote cifra el tráfico de sincronización por HTTPS y depende del cifrado en reposo en servidor de Google Firebase, lo que significa que los servidores y desarrolladores conservan acceso técnico al contenido guardado. UpNote aclara explícitamente que no ofrece cifrado de extremo a extremo. Su bloqueo de libretas y notas es solo un código local en el dispositivo: sirve si alguien toma tu portátil, pero no cifra lo que se guarda en Firebase.',
					'Noura cifra los bytes sincronizados en tu dispositivo antes de subirlos para que el servidor solo maneje texto cifrado. Tanto la app nativa en Rust (construida con egui sobre eframe en vez de Electron) como el servidor oficial de sincronización tienen licencia MIT. Cualquiera puede revisar el código que toca sus archivos o verifica su cifrado.',
					'Usar Noura sin conexión en macOS, Windows y Linux es gratis e ilimitado para siempre y sin cuenta. Si quieres sincronización alojada E2EE de conocimiento cero, Noura ofrece Free ($0, 100 MB, 1 espacio, hasta 4 miembros, 5 MB máx. por archivo), Standard ($4/mes facturado anual o $5 mensual, 1 GB, hasta 20 miembros, 5 MB máx. por archivo) y Plus ($8/mes anual o $10 mensual, 10 GB, 10 espacios, hasta 20 miembros, 200 MB máx. por archivo). Si prefieres no pagar nunca por sincronización alojada, corre el servidor oficial MIT en SQLite o PostgreSQL sin costo de licencia.',
				],
			},
			{
				id: 'calendar-tasks-transcription-and-plugins',
				heading:
					'Tareas, Proyectos, Calendario, transcripción sin conexión y plugins WebAssembly aislados',
				paragraphs: [
					'UpNote incluye un filtro Todo sencillo sobre las casillas de tus notas, pero no va más allá de tomar notas. Cuadrículas de calendario, tableros de proyecto, dictado sin conexión, transcripción de reuniones, plugins y API pública quedan fuera de su alcance.',
					'Noura reúne archivos, búsqueda de texto completo, editor Markdown visual y motor de voz local en un núcleo compacto en Rust, y entrega cada flujo adicional como un plugin WebAssembly opcional y reemplazable en Wasmtime bajo el mismo límite de permisos disponible para desarrolladores en Rust y TypeScript. Activa solo lo que cada carpeta necesita en Ajustes > Complementos:',
				],
				bullets: [
					'Calendario muestra cuadrículas interactivas de mes, semana y día junto a tareas con fecha directo desde tu carpeta Markdown.',
					'Tareas ofrece vistas de Hoy, Próximos 7 días, Todas y Mis listas con vencimientos, prioridades y enlaces directos a tus notas.',
					'Proyectos organiza trabajo en varios pasos en vistas de Tablero, Lista y Archivos respaldadas por los mismos archivos planos.',
					'Dictado y Transcripción de reuniones capturan el micrófono o el audio del sistema sin conexión en tu equipo y guardan transcripciones limpias en Markdown directo en disco, sin subir nada a la nube.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Aplicación de escritorio de Noura mostrando la cuadrícula nativa del plugin de Calendario vinculada a archivos locales',
					caption:
						'Noura Calendario corre como un plugin WebAssembly oficial, mostrando vistas de mes, semana y día directamente desde archivos comunes de tu carpeta.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-and-local-mcp',
				heading:
					'Agentes Markdown persistentes (Orbs) y MCP local frente a un silo de notas cerrado',
				paragraphs: [
					'Como UpNote guarda las notas en HTML dentro de Firebase sin API pública ni integración MCP, conectar flujos de IA o agentes de código a tu biblioteca te obliga a copiar texto a mano o lanzar exportaciones periódicas a Markdown pagando un plan Premium.',
					'Noura lleva la IA directo a tu carpeta Markdown local mediante chat integrado, noura mcp local y Orbs. Un Orb es un agente persistente descrito en un archivo Markdown común. Guarda su memoria a largo plazo como Markdown junto a tus notas y corre bajo demanda, según horario o cuando ocurre un evento en la carpeta (por ejemplo, convertir una transcripción recién terminada en tareas asignadas y actualizar la ficha del proyecto).',
					'Los controles de seguridad corren en el motor en Rust en lugar de depender de la redacción del prompt. Cada Orb opera bajo Grants firmados por dispositivo que restringen qué carpetas, herramientas y servidores de red puede usar. Cuando una ejecución lee datos externos no confiables de la web, una edición compartida o una herramienta, Noura aplica la Regla de dos (Rule of Two) y pausa llamadas salientes antes de que texto local salga de tu equipo. Los Orbs soportan claves API propias (BYOK), inicio de sesión de ChatGPT Plus/Pro y modelos locales de Ollama, mientras herramientas como Claude Code y Cursor trabajan sobre la misma carpeta vía noura mcp local o directo en disco.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat de IA y Orbs de Noura trabajando directamente sobre archivos Markdown locales bajo permisos explícitos',
					caption:
						'Los Orbs de Noura guardan memoria persistente en Markdown plano y ejecutan tareas programadas o por eventos bajo Grants firmados y controles de la Regla de dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa lado a lado: Noura vs. UpNote',
				paragraphs: [
					'UpNote optimiza libretas enriquecidas baratas en varios dispositivos, incluidos iOS y Android hoy. Noura optimiza el control sobre archivos Markdown planos, velocidad nativa en Rust bajo licencia MIT, cifrado E2EE de conocimiento cero, plugins modulares y agentes integrados.',
				],
				table: {
					headers: ['Criterio', 'Noura', 'UpNote'],
					rows: [
						[
							'Licencia y código',
							'Código abierto MIT (app de escritorio y servidor de sincronización)',
							'Código cerrado, aplicación propietaria',
						],
						[
							'Motor de escritorio',
							'Binario nativo en Rust + egui (macOS, Windows, Linux)',
							'Electron en macOS, Windows y Linux',
						],
						[
							'Formato de almacenamiento',
							'Archivos Markdown (.md) en una carpeta local; caché SQLite desechable',
							'HTML propietario sincronizado en Google Firebase (sin carpeta .md viva en disco)',
						],
						[
							'Límites de notas y tamaño',
							'Sin límite de notas ni tope de 1 MB sin conexión; E2EE alojado hasta 5 MB (Free/Standard) o 200 MB (Plus) por archivo',
							'Plan gratuito limitado a 50 notas; máximo 1 MB por nota (~300,000 caracteres con HTML); <20 MB por adjunto',
						],
						[
							'Cifrado y sincronización',
							'Sincronización E2EE de conocimiento cero alojada o servidor MIT autoalojado (SQLite/PostgreSQL)',
							'HTTPS en tránsito + cifrado Firebase en reposo; sin E2EE (solo bloqueo por código local)',
						],
						[
							'Precios en 2026',
							'Escritorio gratuito ilimitado; E2EE alojado $0 Free (100 MB), $4/mes anual Standard (1 GB), $8/mes anual Plus (10 GB); $0 autoalojado',
							'Free $0 (50 notas, dispositivos ilimitados, sin importación/exportación Markdown); Premium $1.99/mes o $39.99 de por vida',
						],
						[
							'Tareas, Proyectos y Calendario',
							'Plugins Wasm opcionales integrados: Tareas, Proyectos (Tablero/Lista/Archivos), Calendario',
							'Filtro Todo básico sobre casillas en notas; sin vista de Calendario ni tableros de Proyectos',
						],
						[
							'Voz y transcripción',
							'Dictado y Transcripción de reuniones sin conexión directo a Markdown',
							'Sin función integrada',
						],
						[
							'Plugins y API pública',
							'Plugins WebAssembly aislados (SDK en Rust o TypeScript) + noura mcp local',
							'Sin entorno de plugins ni API pública',
						],
						[
							'IA y agentes persistentes',
							'Chat de IA integrado, noura mcp local y Orbs (memoria Markdown, horarios/eventos, Grants, Regla de dos; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Sin función integrada',
						],
						[
							'Plataformas',
							'macOS, Windows y Linux nativos (iOS y Android en la hoja de ruta)',
							'macOS, Windows, Linux (Electron) + iOS en Swift y Android en Kotlin nativos; sin app web',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Qué app encaja con tu forma de trabajar',
				paragraphs: [
					'Quédate en UpNote si necesitas hoy apps nativas en Swift para iOS y Kotlin para Android, prefieres el diseño clásico de tres paneles estilo Evernote, buscas una opción en la nube vitalicia de $39.99 y aceptas el cifrado en servidor de Firebase junto a los límites de 1 MB por nota y 20 MB por adjunto.',
					'Elige Noura si quieres archivos Markdown planos en disco con acceso libre (sin exportación de pago ni tope de 50 notas), cifrado de extremo a extremo de conocimiento cero con autoalojamiento MIT, velocidad nativa en Rust en vez de Electron, Tareas, Proyectos, Calendario y transcripción de reuniones sin conexión integrados, además de agentes persistentes Orbs y MCP local sobre tu propia carpeta.',
					'Si ya tienes UpNote Premium, exporta tus libretas a Markdown (UpNote genera archivos .md junto a una subcarpeta Files para los adjuntos), copia esa carpeta a tu disco y ábrela directamente en Noura en macOS, Windows o Linux.',
				],
			},
		],
		takeaways: [
			'UpNote almacena las notas en HTML propietario sobre Google Firebase con límite de 1 MB por nota, <20 MB por adjunto e importación/exportación Markdown de pago; Noura guarda cada nota, tarea, proyecto, calendario y transcripción como archivos .md comunes en una carpeta local.',
			'UpNote es de código cerrado sobre Electron sin cifrado de extremo a extremo (solo código local); Noura es código abierto MIT en Rust nativo con sincronización E2EE de conocimiento cero y autoalojamiento por $0.',
			'UpNote ofrece apps móviles nativas para iOS y Android hoy por $1.99/mes o $39.99 de por vida, mientras Noura se enfoca ahora en macOS, Windows y Linux nativos con Tareas, Proyectos, Calendario, transcripción sin conexión, plugins Wasm aislados, MCP local y agentes Orbs.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Joplin',
				href: '/es/blog/noura-vs-joplin/',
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
				label: 'Transcripción gratuita de reuniones sin conexión',
				href: '/es/blog/free-offline-meeting-transcription-macos-windows-linux/',
			},
		],
		faqs: [
			{
				question: '¿UpNote ofrece cifrado de extremo a extremo?',
				answer:
					'No. UpNote protege la sincronización con HTTPS en tránsito y cifrado en reposo en servidor de Google Firebase, lo que deja a los desarrolladores acceso técnico a los datos sincronizados. El bloqueo de UpNote es solo un código local en el dispositivo. Noura cifra los bytes sincronizados en tu equipo antes de subirlos para que el servidor solo vea texto cifrado.',
			},
			{
				question: '¿UpNote guarda archivos Markdown planos en el disco como Noura?',
				answer:
					'No. UpNote guarda las notas en un formato HTML propietario sincronizado por Google Firebase, y tanto importar como exportar Markdown exigen suscripción Premium. Noura guarda cada nota, tarea, proyecto, evento de calendario y transcripción como archivos .md planos dentro de una carpeta local tuya.',
			},
			{
				question: '¿Cuáles son los límites del plan gratuito y de tamaño de archivo en UpNote?',
				answer:
					'El plan gratuito de UpNote sincroniza en dispositivos ilimitados, pero frena en 50 notas totales y restringe importación/exportación Markdown, tablas, adjuntos y bloqueo de notas a Premium ($1.99/mes o $39.99 de por vida). Cada nota tiene un tope de 1 MB (~300,000 caracteres incluyendo marcado HTML) y cada adjunto debe pesar menos de 20 MB.',
			},
			{
				question: '¿Puedo migrar mis libretas de UpNote a Noura?',
				answer:
					'Sí. Desde UpNote Premium, exporta tus libretas a Markdown, lo que crea archivos .md junto a una carpeta Files para imágenes y adjuntos. Copia esa carpeta a tu equipo y ábrela directamente en Noura en macOS, Windows o Linux.',
			},
			{
				question: '¿Noura tiene aplicaciones móviles como UpNote?',
				answer:
					'Todavía no. UpNote ya cuenta con apps nativas en Swift para iOS y Kotlin para Android (sin app web). Noura corre hoy de forma nativa en Rust sobre macOS, Windows y Linux, con clientes de iOS y Android planificados en la hoja de ruta.',
			},
		],
	},
};
