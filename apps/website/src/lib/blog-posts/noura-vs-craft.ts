import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-craft',
		title:
			'Noura vs. Craft: Plain Markdown Files, E2EE Sync, and Orbs Beyond Closed Cloud Docs',
		metaTitle: 'Noura vs. Craft: Plain Markdown, E2EE & Orbs | Noura',
		description:
			'Compare Noura and Craft Docs on plain Markdown vs. JSON External Locations, E2EE sync, MIT licensing, offline transcription, 2026 pricing, and Orbs agents.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Craft Docs earns its reputation for Apple-native polish, nested visual pages, and custom-domain web publishing. Noura takes a different direction: ordinary Markdown files in one folder on disk, a native Rust desktop app under the MIT license, end-to-end encrypted sync, built-in offline transcription, and long-running Orbs agents.',
		heroVisual: {
			src: '/blog/noura-vs-craft.webp',
			alt: 'Noura vs. Craft comparison graphic showing the Noura and Craft app icons side by side',
			caption:
				'Craft focuses on visual cloud documents across Apple and mobile devices. Noura keeps notes, tasks, projects, calendar entries, transcripts, and agent memory as plain Markdown files in one folder.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'craft-strengths-and-storage-limits',
				heading: 'Craft’s visual polish vs. how your files are actually stored',
				paragraphs: [
					'Craft is one of the most polished writing apps on Apple hardware. On macOS, iOS, and iPadOS, documents feel fluid and tactile, with nested subpages, colored card layouts, embedded Whiteboards, Tasks, Daily Notes, and Collections (lightweight tables supporting up to roughly 1,000 rows and 20 fields). Turning a document into a branded webpage on a custom domain takes a couple of clicks, and Craft backs its cloud service with SOC 2 Type I and II certification plus a free Education plan.',
					'Craft has also closed several of its older platform gaps. It launched an official Android app in November 2025, improved Windows and Web parity, added remote Streamable HTTP MCP support, and opened Craft Assistant to BYOK (OpenAI and Anthropic) as well as on-device local models. Paid Plus spaces include 1 TB of storage per space, which is generous if your docs hold heavy media.',
					'The main trade-off is where your writing lives. Standard Craft spaces store everything inside Craft’s proprietary cloud database. Even if you opt into Craft’s External Locations to keep a space on disk, Craft writes internal JSON files rather than plain .md notes. External Locations also turn off web sharing and comments, come with a single-device recommendation to prevent sync conflicts, and still require a manual export whenever you want Markdown. That export flattens Craft’s visual cards, styling, and Collections.',
				],
				figure: {
					src: '/blog/apps/craft.webp',
					alt: 'Craft macOS interface showing the All Docs, Tasks, Calendar, and Folders sidebar beside a grid of colored document cards',
					caption:
						'Craft on macOS with the All Docs, Tasks, Calendar, and Folders sidebar beside its card-based document grid.',
					width: 1920,
					height: 781,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading: 'Real Markdown files in one folder on disk',
				paragraphs: [
					'Noura stores notes, tasks, project briefs, calendar items, meeting transcripts, and AI conversations as ordinary .md files inside a single folder you control. You never run an export step to read your work outside the app.',
					'Because the folder itself is the source of truth, VS Code, Neovim, Git, rsync, and local coding agents can read and edit live workspace files directly on disk without going through a remote MCP round-trip. Unchanged notes stay byte-for-byte identical when opened and closed, and stable object IDs survive file moves and renames inside Noura or Finder.',
					'Noura still uses SQLite for fast full-text search, strictly outside your workspace folder as a disposable cache. Delete every index.sqlite file on disk and Noura rebuilds the exact same state from your plain Markdown files.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every note, task, project brief, calendar record, and transcript in Noura maps to an ordinary Markdown file on your drive.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'plugins-tasks-and-transcription',
				heading:
					'Sandboxed WebAssembly plugins, built-in Tasks, and offline transcription',
				paragraphs: [
					'Craft includes built-in Tasks and Daily Notes, though extending Craft beyond its first-party features hit a dead end after Craft deprecated its CraftX third-party extension system. Craft also has no built-in audio dictation or meeting transcription, so people who record calls or voice notes end up stitching together tools like Cleft, Ottex, or Apple Shortcuts and pasting the result into Craft.',
					'Noura uses a small native Rust core (built with egui via eframe) that owns local files, search, the WYSIWYG Markdown editor, and the local speech kernel. Every workflow beyond notes ships as an optional, replaceable WebAssembly plugin running inside Wasmtime on the exact same capability boundary available to third-party Rust and TypeScript plugins. Toggle what you want per folder in Settings > Plugins:',
				],
				bullets: [
					'Tasks gives you Today, Next 7 days, All, and My lists views with due dates, priorities, and direct links to workspace notes.',
					'Projects organizes larger work across Board, List, and Files views backed by the same Markdown folder.',
					'Calendar renders month, week, and day grids alongside dated tasks without separate calendar glue.',
					'Dictation and Meeting Transcription capture microphone or system audio locally offline and write clean Markdown transcripts straight into your folder with zero cloud upload.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura native Tasks plugin showing Today, Next 7 days, All, and My lists views inside the Rust desktop app',
					caption:
						'Noura Tasks runs as a first-party WebAssembly plugin with native desktop views backed by plain Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-craft-assistant',
				heading: 'Long-running workspace agents (Orbs) vs. Craft Assistant',
				paragraphs: [
					'Craft Assistant is helpful while you are editing a page. In 2025 and 2026 Craft added BYOK support for OpenAI and Anthropic keys, on-device local models, and remote Streamable HTTP MCP so external clients can query your Craft spaces over the network. On Craft’s hosted AI side, the free Starter tier is capped at 15–25 lifetime one-time sessions, while Plus includes 25–50 monthly (or 250–500 annual) cloud AI sessions. Even with MCP, Craft Assistant remains an interactive helper that waits for you to prompt it inside a document.',
					'In 2026, everyday agent work has moved past single-page chat toward persistent, long-running agents that keep memory and run on schedules or triggers. Right now people choose between two awkward options: maintaining a DIY local daemon like OpenClaw on their own machine, or handing files and credentials to cloud VMs like Claude Duet, Grok Bot, Meta Muse, and Manus. When Manus had to wipe months of user data during its 2026 Meta acquisition unwind, it showed the downside of leaving agent memory and working files on a vendor’s virtual machine.',
					'Noura builds persistent agents directly into your local Markdown folder through Orbs. An Orb is a plain Markdown file with instructions, keeps its long-term memory as Markdown beside your notes, and runs on demand, on a schedule, or when a workspace event fires (for example, right after a meeting transcript finishes).',
					'Permission checks live in the Rust runtime rather than trusting a prompt to behave. Each Orb runs under signed per-device Grants limiting which folders, tools, and network hosts it can reach. Whenever a run reads untrusted input from the web, a shared edit, or a tool response, Noura enforces the Rule of Two and pauses outbound calls before workspace text can leave your computer. Orbs work with BYOK API keys, ChatGPT Plus/Pro sign-in, or local Ollama models, and external coding agents can connect through local noura mcp over the same Rust services or edit the folder directly.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Noura AI chat and Orbs interface working directly on local Markdown files under explicit permission grants',
					caption:
						'Noura Orbs run scheduled and event-driven routines directly on your Markdown folder, storing persistent memory in plain files under signed Grants and Rule of Two checks.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-pricing-and-platforms',
				heading: 'End-to-end encryption, 2026 pricing, and platform support',
				paragraphs: [
					'Craft protects synced documents with TLS in transit and AWS server-side encryption at rest, backed by SOC 2 Type I and II audits. Craft explicitly does not offer end-to-end encryption, which means Craft’s servers hold the technical ability to access stored content. Noura encrypts synced workspace bytes on your device before upload so the sync server sees only ciphertext. Both Noura’s desktop app and its official sync server are open source under the MIT license, letting you self-host encrypted sync on SQLite or PostgreSQL at zero license cost.',
					'Pricing reflects two different business models. Craft’s free Starter tier caps you at 1,500 blocks, 1 GB of storage, 1 personal space, and 15–25 lifetime AI sessions. Removing the block ceiling requires Craft Plus at $10/mo monthly or $96/yr ($8/mo annual) for unlimited blocks, 10 personal spaces, and 1 TB per space; Craft Family costs $18/mo or $180/yr for up to 6 accounts, and Team starts around $5–$6/member/mo with a 3-member minimum (students and teachers qualify for a free Education plan).',
					'Noura’s native Rust desktop app is free, MIT open source, and unlimited offline with no block cap and no account required. If you want hosted end-to-end encrypted sync, Noura offers Free ($0, 100 MB, 1 workspace, up to 4 members), Standard ($4/mo billed yearly or $5 monthly, 1 GB, up to 20 members), and Plus ($8/mo yearly or $10 monthly, 10 GB, 10 workspaces, up to 20 members), alongside free MIT self-hosting.',
					'Platform coverage is a clear trade-off today. Craft runs on macOS, iOS, iPadOS, Windows, Web, and (since November 2025) Android, with no official Linux desktop app. Noura runs natively on macOS, Windows, and Linux right now, while iOS and Android clients are still ahead on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. Craft',
				paragraphs: [
					'Both apps care deeply about native desktop speed and daily writing ergonomics. They diverge on file formats, encryption, open-source licensing, extensibility, and autonomous agents.',
				],
				table: {
					headers: ['Capability', 'Noura', 'Craft'],
					rows: [
						[
							'License & source',
							'MIT open source (desktop app and sync server)',
							'Closed source, proprietary SaaS',
						],
						[
							'Storage format',
							'Plain Markdown (.md) files in one folder; disposable external SQLite cache',
							'Proprietary cloud DB; External Locations store JSON (not .md) with limited features',
						],
						[
							'External editors & Git',
							'Full live editing and clean Git diffs; unchanged files stay byte-for-byte identical',
							'No live .md folder editing; exporting strips cards, styling, and Collections',
						],
						[
							'Encryption & sync',
							'Zero-knowledge E2EE hosted sync or MIT self-hosted server (SQLite/PostgreSQL)',
							'TLS in transit + AWS encryption at rest (SOC 2 Type I & II); no E2EE',
						],
						[
							'2026 pricing',
							'Free unlimited desktop; hosted E2EE $0 Free (100 MB), $4/mo yr Standard, $8/mo yr Plus; $0 self-host',
							'Starter $0 (1,500 blocks, 1 GB); Plus $10/mo or $96/yr (1 TB/space); Family $18/mo; Team ~$5–$6/member/mo (min 3); free Education',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in Wasm plugins: Tasks (Today, Next 7 days, All, My lists), Projects (Board, List, Files), Calendar',
							'Built-in Tasks, Daily Notes, and Collections (up to ~1,000 rows / 20 fields)',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription into Markdown',
							'None built in (requires external tools like Cleft, Ottex, or Shortcuts)',
						],
						[
							'Extensibility',
							'Sandboxed WebAssembly plugins (Rust or TypeScript SDK) on one capability boundary',
							'CraftX third-party extensions discontinued',
						],
						[
							'AI & long-running agents',
							'Built-in AI chat, local noura mcp, and Orbs (Markdown memory, schedules/events, Grants, Rule of Two; BYOK, ChatGPT Plus/Pro, Ollama)',
							'In-doc Craft Assistant (BYOK OpenAI/Anthropic, local models, 15–25 lifetime Starter / 25–50 mo Plus cloud sessions) + remote Streamable HTTP MCP',
						],
						[
							'Web publishing & Whiteboards',
							'Local-first focus; no visual web publishing or built-in whiteboard yet',
							'Custom-domain aesthetic web publishing, visual cards, and embedded Whiteboards',
						],
						[
							'Platforms',
							'Native macOS, Windows, and Linux (iOS & Android on roadmap)',
							'macOS, iOS, iPadOS, Windows, Web, Android (since Nov 2025); no official Linux app',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which workspace fits how you work',
				paragraphs: [
					'Stay with Craft if you want polished Apple-native pages, custom-domain web publishing, embedded Whiteboards, lightweight Collections, 1 TB per space for media-heavy docs, a free Education plan, or mobile apps on iOS, iPadOS, and Android today.',
					'Choose Noura if you want plain Markdown files on disk that work directly with Git and external editors, zero-knowledge end-to-end encryption with optional MIT self-hosting, a native Linux, macOS, and Windows desktop app with no 1,500-block limit, built-in offline dictation and meeting transcription, sandboxed WebAssembly plugins, and persistent Orbs agents that run safely on your own folder.',
					'To test Noura with your existing writing, export a Craft folder or space as Markdown, open that folder directly in Noura on macOS, Windows, or Linux, and turn on only the plugins you want in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'Craft keeps standard spaces in a proprietary cloud database and writes JSON rather than plain .md in External Locations; Noura stores notes, tasks, projects, calendar items, transcripts, and agent memory as ordinary Markdown files on disk.',
			'Craft explicitly does not offer end-to-end encryption, discontinued CraftX plugins, and caps its free tier at 1,500 blocks; Noura is MIT open source on macOS, Windows, and Linux with zero-knowledge E2EE sync, $0 self-hosting, built-in offline transcription, and sandboxed WebAssembly plugins.',
			'Craft Assistant waits for prompts inside a document, whereas Noura Orbs run on schedules and workspace events with persistent Markdown memory, signed Grants, and Rule of Two outbound checks.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Obsidian',
				href: '/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Notion',
				href: '/blog/noura-vs-notion/',
			},
			{
				label: 'Best Obsidian alternatives',
				href: '/blog/best-obsidian-alternatives/',
			},
			{
				label: 'Best Notion alternatives',
				href: '/blog/best-notion-alternatives/',
			},
		],
		faqs: [
			{
				question: 'Does Craft store plain Markdown files in External Locations?',
				answer:
					'No. Craft’s External Locations save documents as Craft JSON files rather than plain .md files, disable web sharing and comments, and recommend single-device access to avoid sync conflicts. Noura stores every note, task, project, calendar entry, and transcript as plain Markdown directly in your folder.',
			},
			{
				question: 'Does Craft offer end-to-end encryption like Noura?',
				answer:
					'No. Craft uses TLS in transit and AWS server-side encryption at rest with SOC 2 Type I and II certification, and explicitly does not offer end-to-end encryption. Noura encrypts all synced bytes on your device before upload on both its hosted plans and its MIT-licensed self-hosted sync server.',
			},
			{
				question: 'Can I move my Craft documents into Noura?',
				answer:
					'Yes. Export a folder or space from Craft as Markdown, unpack the exported files onto your drive, and open that folder directly in Noura. Plain text, headings, links, and folder structure carry over cleanly; Craft-specific visual cards, Collections, and embedded Whiteboards flatten into standard Markdown during export.',
			},
			{
				question:
					'How do Noura Orbs compare to Craft Assistant and remote MCP?',
				answer:
					'Craft Assistant helps interactively inside open documents (supporting BYOK OpenAI/Anthropic keys, local models, and remote Streamable HTTP MCP). Noura Orbs are long-running agents defined in Markdown that run on schedules or workspace events, keep persistent Markdown memory inside your folder, and obey runtime-enforced Grants and Rule of Two outbound checks alongside local noura mcp.',
			},
			{
				question: 'Which platforms do Craft and Noura support in 2026?',
				answer:
					'Craft supports macOS, iOS, iPadOS, Windows, Web, and Android (launched in November 2025), with no official Linux desktop app. Noura ships native Rust desktop apps for macOS, Windows, and Linux today, with iOS and Android apps planned on the roadmap.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-craft',
		title:
			'Noura vs Craft : fichiers Markdown, chiffrement E2EE et Orbs hors du cloud fermé',
		metaTitle: 'Noura vs Craft : Markdown, E2EE et Orbs | Noura',
		description:
			'Comparez Noura et Craft : fichiers Markdown contre emplacements externes JSON, chiffrement E2EE, licence MIT, transcription locale, tarifs 2026 et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Craft Docs brille par sa finition native sur Apple, ses pages visuelles imbriquées et la publication web sur domaine personnalisé. Noura suit une autre voie : des fichiers Markdown ordinaires dans un dossier sur disque, une application Rust sous licence MIT, une synchronisation chiffrée de bout en bout, la transcription hors ligne et des agents durables nommés Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-craft.webp',
			alt: 'Visuel comparatif Noura et Craft présentant les icônes des deux applications côte à côte',
			caption:
				'Craft mise sur des documents visuels en ligne sur Apple et mobile. Noura range notes, tâches, projets, calendrier, transcriptions et mémoire d’agents en fichiers Markdown dans un seul dossier.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'craft-strengths-and-storage-limits',
				heading:
					'La finition visuelle de Craft face au stockage réel de vos fichiers',
				paragraphs: [
					'Craft reste l’une des applications d’écriture les plus soignées sur matériel Apple. Sur macOS, iOS et iPadOS, les pages imbriquées, les cartes colorées, les tableaux blancs intégrés (Whiteboards), les tâches, les notes journalières et les Collections (des tableaux légers gérant jusqu’à environ 1 000 lignes et 20 champs) répondent au doigt et à l’œil. Publier un document sur son propre domaine web prend deux clics, et Craft s’appuie sur une certification SOC 2 Type I et II ainsi qu’un forfait Éducation gratuit.',
					'Craft a aussi comblé plusieurs retards de plateforme. L’application Android officielle est sortie en novembre 2025, la parité sur Windows et le Web a progressé, le protocole MCP distant (Streamable HTTP) est pris en charge et Craft Assistant accepte désormais vos propres clés API (OpenAI et Anthropic) ainsi que des modèles locaux sur l’appareil. Le forfait Plus offre en outre 1 To de stockage par espace, appréciable pour les documents riches en médias.',
					'La principale limite tient à l’endroit où résident vos textes. Les espaces standards de Craft vivent dans sa base infonuagique propriétaire. Même si vous activez les emplacements externes (External Locations) pour stocker un espace sur disque, Craft écrit des fichiers JSON internes et non des fichiers .md ordinaires. Ce mode désactive le partage web et les commentaires, reste recommandé sur un seul appareil pour éviter les conflits de synchronisation, et impose un export manuel qui aplatit les cartes, la mise en page et les Collections.',
				],
				figure: {
					src: '/blog/apps/craft.webp',
					alt: 'Interface macOS de Craft affichant la barre latérale All Docs, Tasks, Calendar et Folders à côté d’une grille de cartes de documents colorées',
					caption:
						'Craft sur macOS avec sa barre latérale All Docs, Tasks, Calendar et Folders à côté de sa grille de cartes de documents.',
					width: 1920,
					height: 781,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading: 'De vrais fichiers Markdown dans un seul dossier sur disque',
				paragraphs: [
					'Noura enregistre vos notes, tâches, fiches de projet, événements de calendrier, transcriptions de réunions et conversations IA sous forme de fichiers .md ordinaires dans un dossier qui vous appartient. Aucune étape d’export n’est nécessaire pour lire votre travail hors de l’application.',
					'Comme le dossier sur disque fait foi, VS Code, Neovim, Git, rsync et vos agents de code locaux lisent et modifient vos fichiers en direct sans aller-retour MCP distant. Les notes inchangées restent identiques octet pour octet à l’ouverture et à la fermeture, et des identifiants stables survivent aux déplacements et renommages dans Noura ou dans le Finder.',
					'Noura utilise bien SQLite pour la recherche plein texte, mais strictement en dehors du dossier de travail comme simple cache jetable. Supprimez chaque fichier index.sqlite sur disque et Noura reconstruit exactement le même état à partir de vos fichiers Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espace de travail Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte dans l’éditeur Rust natif',
					caption:
						'Chaque note, tâche, fiche de projet, entrée de calendrier et transcription dans Noura correspond à un fichier Markdown ordinaire sur votre disque.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'plugins-tasks-and-transcription',
				heading:
					'Extensions WebAssembly isolées, Tâches intégrées et transcription hors ligne',
				paragraphs: [
					'Craft propose des tâches et des notes journalières intégrées, mais son extensibilité s’est refermée avec l’arrêt des extensions tierces CraftX. Craft n’inclut pas non plus de dictée vocale ni de transcription de réunions, ce qui pousse beaucoup d’utilisateurs à enchaîner Cleft, Ottex ou des raccourcis Apple avant de coller le texte dans Craft.',
					'Noura repose sur un noyau Rust natif léger (construit avec egui via eframe) qui gère les fichiers locaux, la recherche, l’éditeur Markdown visuel et le moteur vocal local. Chaque module au-delà des notes est une extension WebAssembly optionnelle et remplaçable, exécutée dans Wasmtime sur la même frontière de permissions que les extensions tierces écrites en Rust ou en TypeScript. Activez uniquement ce qui sert dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Tâches offre les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Toutes (All) et Mes listes (My lists) avec échéances, priorités et liens vers vos notes.',
					'Projets organise les chantiers plus longs en vues Tableau (Board), Liste (List) et Fichiers (Files) adossées au même dossier Markdown.',
					'Calendrier affiche les grilles mois, semaine et jour avec vos tâches datées sans bricolage externe.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système hors ligne sur votre ordinateur et écrivent directement une note Markdown dans votre dossier, sans envoi vers un nuage.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Extension native Tâches de Noura affichant les vues Aujourd’hui, 7 prochains jours, Toutes et Mes listes dans l’application Rust',
					caption:
						'Noura Tâches fonctionne comme une extension WebAssembly intégrée avec une interface native adossée à des fichiers Markdown.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-craft-assistant',
				heading: 'Des agents durables (Orbs) face à Craft Assistant',
				paragraphs: [
					'Craft Assistant aide bien quand on rédige une page. Entre 2025 et 2026, Craft a ajouté l’usage de clés API personnelles (OpenAI et Anthropic), des modèles locaux sur l’appareil et un serveur MCP distant (Streamable HTTP) pour interroger ses espaces à distance. Côté IA hébergée par Craft, le forfait gratuit Starter limite l’usage à 15–25 sessions à vie, tandis que Plus accorde 25–50 sessions par mois (ou 250–500 par an). Même avec MCP, Craft Assistant reste un assistant interactif qui attend vos demandes dans un document ouvert.',
					'En 2026, le travail avec l’IA a basculé vers des agents persistants qui conservent une mémoire et tournent selon un horaire ou un événement. Beaucoup se retrouvent coincés entre deux extrêmes : maintenir un démon local bricolé comme OpenClaw sur leur poste, ou confier fichiers et accès à des machines virtuelles hébergées comme Claude Duet, Grok Bot, Meta Muse ou Manus. En 2026, Manus a dû effacer des mois de données utilisateurs lors du dénouement de son rachat par Meta, ce qui rappelle le risque de laisser sa mémoire de travail sur la VM d’un fournisseur.',
					'Noura intègre des agents persistants directement dans votre dossier Markdown local avec les Orbs. Un Orb se décrit dans un fichier Markdown ordinaire, enregistre sa mémoire à long terme en Markdown à côté de vos notes et se déclenche à la demande, selon un calendrier ou sur un événement du dossier (par exemple dès qu’une transcription de réunion se termine).',
					'Les garde-fous résident dans le noyau Rust plutôt que dans la bonne volonté d’un prompt. Chaque Orb obéit à des autorisations signées par appareil (Grants) qui bornent ses dossiers, ses outils et ses hôtes réseau. Dès qu’une exécution lit une entrée externe non fiable (web, édition partagée ou retour d’outil), Noura applique la règle de deux (Rule of Two) et suspend tout appel sortant avant qu’un texte de votre dossier ne quitte l’appareil. Les Orbs fonctionnent avec vos clés API (BYOK), une connexion ChatGPT Plus/Pro ou des modèles locaux Ollama, et les agents externes peuvent aussi passer par noura mcp en local ou éditer directement le dossier.',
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
				id: 'encryption-pricing-and-platforms',
				heading: 'Chiffrement de bout en bout, tarifs 2026 et plateformes',
				paragraphs: [
					'Craft protège les documents synchronisés par TLS en transit et chiffrement côté serveur AWS au repos, avec audits SOC 2 Type I et II. Craft indique toutefois clairement ne pas proposer de chiffrement de bout en bout (E2EE) : ses serveurs conservent la capacité technique d’accéder aux données hébergées. Noura chiffre chaque octet synchronisé sur votre appareil avant l’envoi, si bien que le serveur ne reçoit que des données chiffrées. L’application de bureau et le serveur de synchronisation officiel sont tous deux publiés sous licence MIT, ce qui permet d’auto-héberger la synchronisation chiffrée sur SQLite ou PostgreSQL gratuitement.',
					'Les tarifs reflètent deux modèles économiques distincts. Le forfait gratuit Starter de Craft plafonne votre usage à 1 500 blocs, 1 Go de stockage, 1 espace personnel et 15–25 sessions IA à vie. Lever la limite de blocs demande Craft Plus à 10 $/mois au mois ou 96 $/an (8 $/mois en annuel) pour des blocs illimités, 10 espaces personnels et 1 To par espace ; Family coûte 18 $/mois ou 180 $/an jusqu’à 6 comptes, et Team démarre autour de 5–6 $/membre/mois avec un minimum de 3 membres (les étudiants et enseignants bénéficient d’un forfait Éducation gratuit).',
					'L’application de bureau Rust de Noura est gratuite, libre sous licence MIT et illimitée hors ligne, sans plafond de blocs ni création de compte. Si vous optez pour la synchronisation chiffrée hébergée, Noura propose Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois en annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres), en plus de l’auto-hébergement MIT gratuit.',
					'Sur les plateformes, le compromis est net aujourd’hui. Craft couvre macOS, iOS, iPadOS, Windows, le Web et Android (depuis novembre 2025), sans application de bureau Linux officielle. Noura fonctionne nativement sur macOS, Windows et Linux dès maintenant, tandis que les applications iOS et Android restent prévues sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs Craft',
				paragraphs: [
					'Les deux applications soignent la réactivité native sur ordinateur et le confort d’écriture. Elles divergent sur le format des fichiers, le chiffrement, la licence libre, les extensions et les agents autonomes.',
				],
				table: {
					headers: ['Critère', 'Noura', 'Craft'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT libre (application de bureau et serveur de synchro)',
							'Code fermé, service SaaS propriétaire',
						],
						[
							'Format de stockage',
							'Fichiers Markdown (.md) dans un dossier ; cache SQLite externe jetable',
							'Base cloud propriétaire ; External Locations en JSON (non .md) à fonctions réduites',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe et diffs Git propres ; fichiers inchangés identiques octet pour octet',
							'Pas d’édition directe en .md ; l’export aplatit cartes, styles et Collections',
						],
						[
							'Chiffrement et synchro',
							'Synchro E2EE zéro-connaissance hébergée ou serveur MIT auto-hébergé (SQLite/PostgreSQL)',
							'TLS en transit + chiffrement serveur AWS (SOC 2 Type I et II) ; pas de E2EE',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité ; E2EE hébergée dès 0 $ (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus ; 0 $ auto-hébergé',
							'Starter 0 $ (1 500 blocs, 1 Go) ; Plus 10 $/mois ou 96 $/an (1 To/espace) ; Family 18 $/mois ; Team ~5–6 $/membre/mois (min 3) ; Éducation gratuit',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm natives : Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes), Projets (Tableau, Liste, Fichiers), Calendrier',
							'Tâches, notes journalières et Collections intégrées (jusqu’à ~1 000 lignes / 20 champs)',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées vers Markdown',
							'Aucune fonction intégrée (passe par Cleft, Ottex ou Raccourcis)',
						],
						[
							'Extensibilité',
							'Extensions WebAssembly isolées (SDK Rust ou TypeScript) sur une même frontière',
							'Extensions tierces CraftX abandonnées',
						],
						[
							'IA et agents durables',
							'Chat IA, noura mcp local et Orbs (mémoire Markdown, horaires/événements, Grants, règle de deux ; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Craft Assistant intégré (BYOK OpenAI/Anthropic, modèles locaux, 15–25 sessions Starter à vie / 25–50 mois Plus) + MCP distant Streamable HTTP',
						],
						[
							'Publication web et tableaux blancs',
							'Priorité au bureau local ; pas de publication web visuelle ni de tableau blanc intégré',
							'Publication web esthétique sur domaine personnalisé, cartes visuelles et Whiteboards intégrés',
						],
						[
							'Plateformes',
							'macOS, Windows et Linux natifs (iOS et Android sur la feuille de route)',
							'macOS, iOS, iPadOS, Windows, Web, Android (depuis nov. 2025) ; pas d’app Linux officielle',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon de travailler',
				paragraphs: [
					'Gardez Craft si vous privilégiez la finition visuelle sur Apple, la publication web sur domaine personnalisé, les tableaux blancs intégrés, les Collections légères, 1 To par espace pour vos médias, le forfait Éducation gratuit ou des applications iOS, iPadOS et Android prêtes aujourd’hui.',
					'Choisissez Noura si vous voulez de vrais fichiers Markdown sur disque compatibles avec Git et vos éditeurs habituels, un chiffrement de bout en bout avec auto-hébergement MIT possible, une application native macOS, Windows et Linux sans plafond de 1 500 blocs, la dictée et la transcription de réunions hors ligne, des extensions WebAssembly isolées et des agents Orbs qui travaillent sur votre dossier en sécurité.',
					'Pour tester Noura à partir de vos notes actuelles, exportez un dossier ou un espace Craft en Markdown, ouvrez ce dossier directement dans Noura sur macOS, Windows ou Linux, puis activez les extensions utiles dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'Craft garde ses espaces standards dans une base cloud propriétaire et écrit du JSON (non du .md) dans ses emplacements externes ; Noura enregistre notes, tâches, projets, calendrier, transcriptions et mémoire d’agents en fichiers Markdown ordinaires.',
			'Craft ne propose pas de chiffrement de bout en bout, a arrêté les extensions CraftX et limite son forfait gratuit à 1 500 blocs ; Noura est libre sous licence MIT sur macOS, Windows et Linux, avec synchro E2EE, auto-hébergement gratuit, transcription hors ligne et extensions WebAssembly.',
			'Craft Assistant répond à vos prompts dans un document ouvert, tandis que les Orbs de Noura tournent sur horaires et événements avec mémoire Markdown persistante, Grants signés et règle de deux.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Obsidian',
				href: '/fr/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs Notion',
				href: '/fr/blog/noura-vs-notion/',
			},
			{
				label: 'Meilleures alternatives à Obsidian',
				href: '/fr/blog/best-obsidian-alternatives/',
			},
			{
				label: 'Meilleures alternatives à Notion',
				href: '/fr/blog/best-notion-alternatives/',
			},
		],
		faqs: [
			{
				question:
					'Craft enregistre-t-il de vrais fichiers Markdown dans ses emplacements externes ?',
				answer:
					'Non. Les emplacements externes (External Locations) de Craft stockent vos documents au format JSON interne et non en fichiers .md ordinaires, désactivent le partage web et les commentaires, et restent conseillés sur un seul appareil pour éviter les conflits. Noura enregistre chaque note, tâche, projet, entrée de calendrier et transcription en Markdown directement dans votre dossier.',
			},
			{
				question:
					'Craft propose-t-il le chiffrement de bout en bout comme Noura ?',
				answer:
					'Non. Craft applique TLS en transit et le chiffrement côté serveur AWS au repos avec certification SOC 2 Type I et II, et précise ne pas offrir de chiffrement de bout en bout. Noura chiffre tous les octets synchronisés sur votre appareil avant l’envoi, tant sur ses forfaits hébergés que sur son serveur auto-hébergé sous licence MIT.',
			},
			{
				question: 'Puis-je transférer mes documents Craft vers Noura ?',
				answer:
					'Oui. Exportez un dossier ou un espace depuis Craft au format Markdown, décompressez les fichiers sur votre disque et ouvrez ce dossier directement dans Noura. Le texte, les titres, les liens et les sous-dossiers suivent proprement ; les cartes visuelles, Collections et tableaux blancs propres à Craft sont convertis en Markdown standard lors de l’export.',
			},
			{
				question:
					'Comment les Orbs de Noura se comparent-ils à Craft Assistant et au MCP distant ?',
				answer:
					'Craft Assistant vous assiste de façon interactive dans vos documents ouverts (avec clés BYOK OpenAI/Anthropic, modèles locaux et MCP distant Streamable HTTP). Les Orbs de Noura sont des agents durables définis en Markdown qui tournent sur horaires ou événements du dossier, gardent une mémoire Markdown persistante et obéissent aux Grants signés et à la règle de deux, en plus de noura mcp en local.',
			},
			{
				question: 'Quelles plateformes Craft et Noura prennent-ils en charge en 2026 ?',
				answer:
					'Craft fonctionne sur macOS, iOS, iPadOS, Windows, le Web et Android (lancé en novembre 2025), sans application Linux officielle. Noura propose aujourd’hui des applications natives en Rust pour macOS, Windows et Linux, et les applications iOS et Android suivent sur la feuille de route.',
			},
		],
	},
	es: {
		slug: 'noura-vs-craft',
		title:
			'Noura vs. Craft: archivos Markdown simples, cifrado E2EE y Orbs fuera de la nube cerrada',
		metaTitle: 'Noura vs. Craft: Markdown, E2EE y Orbs | Noura',
		description:
			'Compara Noura y Craft Docs: archivos Markdown frente a ubicaciones externas JSON, sincronización E2EE, licencia MIT, transcripción local, precios 2026 y Orbs.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Craft Docs destaca por su acabado nativo en Apple, sus páginas visuales anidadas y la publicación web con dominio propio. Noura sigue otro camino: archivos Markdown normales en una carpeta de tu disco, una aplicación de escritorio nativa en Rust bajo licencia MIT, sincronización cifrada de extremo a extremo, transcripción sin conexión integrada y agentes persistentes Orbs.',
		heroVisual: {
			src: '/blog/noura-vs-craft.webp',
			alt: 'Gráfico comparativo de Noura y Craft mostrando los iconos de ambas aplicaciones lado a lado',
			caption:
				'Craft se centra en documentos visuales en la nube para dispositivos Apple y móviles. Noura guarda notas, tareas, proyectos, calendario, transcripciones y memoria de agentes como archivos Markdown simples en una carpeta.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'craft-strengths-and-storage-limits',
				heading:
					'El acabado visual de Craft frente a cómo se guardan realmente tus archivos',
				paragraphs: [
					'Craft es una de las aplicaciones de escritura más cuidadas en hardware de Apple. En macOS, iOS y iPadOS los documentos responden con fluidez, con subpáginas anidadas, tarjetas de colores, pizarras integradas (Whiteboards), Tareas, Notas diarias y Collections (tablas ligeras que admiten hasta unas 1000 filas y 20 campos). Convertir un documento en una página web con marca y dominio propio toma un par de clics, y Craft respalda su servicio en la nube con certificaciones SOC 2 Tipo I y II además de un plan gratuito para Educación.',
					'Craft también cerró varias brechas de plataforma que tenía antes. Lanzó una aplicación oficial de Android en noviembre de 2025, mejoró la paridad en Windows y Web, añadió soporte remoto de MCP vía Streamable HTTP y abrió Craft Assistant a claves propias BYOK (OpenAI y Anthropic) así como a modelos locales en el dispositivo. Los espacios Plus de pago incluyen 1 TB de almacenamiento por espacio, algo generoso si trabajas con documentos cargados de multimedia.',
					'La concesión principal está en dónde viven tus textos. Los espacios estándar de Craft guardan todo dentro de la base de datos propietaria en la nube de Craft. Incluso si activas External Locations para mantener un espacio en disco, Craft escribe archivos JSON internos en lugar de notas .md normales. Además, External Locations desactiva el uso compartido web y los comentarios, recomienda usar un solo dispositivo para evitar conflictos de sincronización y sigue exigiendo una exportación manual cada vez que quieres Markdown. Al exportar, se pierden las tarjetas visuales, el formato propio y las Collections.',
				],
				figure: {
					src: '/blog/apps/craft.webp',
					alt: 'Interfaz de Craft en macOS mostrando la barra lateral con All Docs, Tasks, Calendar y Folders junto a una cuadrícula de tarjetas de documentos con colores',
					caption:
						'Craft en macOS con la barra lateral de All Docs, Tasks, Calendar y Folders junto a su cuadrícula de documentos en tarjetas.',
					width: 1920,
					height: 781,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading: 'Archivos Markdown reales en una sola carpeta en disco',
				paragraphs: [
					'Noura guarda notas, tareas, fichas de proyecto, eventos de calendario, transcripciones de reuniones y conversaciones de IA como archivos .md normales dentro de una carpeta que controlas. Nunca hace falta exportar nada para leer tu trabajo fuera de la aplicación.',
					'Como la carpeta es la fuente de verdad, VS Code, Neovim, Git, rsync y tus agentes de código locales leen y editan los archivos directamente en disco sin depender de un servidor MCP remoto. Las notas sin cambios se mantienen idénticas byte por byte al abrirse y cerrarse, y los identificadores estables sobreviven a movimientos y renombrados en Noura o en Finder.',
					'Noura sigue usando SQLite para la búsqueda rápida de texto completo, pero estrictamente fuera de tu carpeta de trabajo como caché desechable. Borra cada archivo index.sqlite del disco y Noura reconstruye el mismo estado desde tus archivos Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando carpetas Markdown simples junto a una nota abierta en el editor nativo en Rust',
					caption:
						'Cada nota, tarea, ficha de proyecto, registro de calendario y transcripción en Noura corresponde a un archivo Markdown normal en tu disco.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'plugins-tasks-and-transcription',
				heading:
					'Plugins WebAssembly aislados, Tareas integradas y transcripción sin conexión',
				paragraphs: [
					'Craft trae Tareas y Notas diarias integradas, pero extender la aplicación más allá de sus funciones oficiales llegó a un punto muerto cuando Craft retiró su sistema de extensiones de terceros CraftX. Tampoco tiene dictado de audio ni transcripción de reuniones integrados, por lo que quienes graban llamadas o notas de voz acaban encadenando herramientas como Cleft, Ottex o Atajos de Apple para pegar el resultado en Craft.',
					'Noura parte de un núcleo nativo en Rust (construido con egui sobre eframe) que se encarga de los archivos locales, la búsqueda, el editor Markdown WYSIWYG y el motor de voz local. Cada flujo adicional funciona como un plugin WebAssembly opcional y reemplazable dentro de Wasmtime, sobre exactamente la misma frontera de capacidades que usan los plugins de terceros en Rust y TypeScript. Activa lo que necesites por carpeta en Ajustes > Complementos:',
				],
				bullets: [
					'Tareas ofrece vistas de Hoy, Próximos 7 días, Todas y Mis listas con fechas límite, prioridades y enlaces directos a las notas del espacio.',
					'Proyectos organiza el trabajo más grande en vistas de Tablero, Lista y Archivos sobre la misma carpeta Markdown.',
					'Calendario muestra cuadrículas de mes, semana y día junto a tus tareas con fecha, sin conectores externos.',
					'Dictado y Transcripción de reuniones graban el micrófono o el audio del sistema localmente sin conexión y escriben transcripciones Markdown limpias directo en tu carpeta, sin subir nada a la nube.',
				],
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Plugin nativo de Tareas en Noura mostrando las vistas Hoy, Próximos 7 días, Todas y Mis listas dentro de la app de escritorio en Rust',
					caption:
						'Tareas de Noura corre como plugin WebAssembly oficial con vistas nativas de escritorio respaldadas por archivos Markdown simples.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-craft-assistant',
				heading:
					'Agentes persistentes (Orbs) frente a Craft Assistant',
				paragraphs: [
					'Craft Assistant resulta práctico mientras editas una página. Entre 2025 y 2026 Craft sumó soporte BYOK para claves de OpenAI y Anthropic, modelos locales en el dispositivo y MCP remoto vía Streamable HTTP para que clientes externos consulten tus espacios por red. En la IA alojada de Craft, el plan gratuito Starter tiene un límite total de 15 a 25 sesiones de por vida, mientras Plus incluye de 25 a 50 sesiones mensuales (o 250 a 500 anuales) en la nube. Incluso con MCP, Craft Assistant sigue siendo un asistente interactivo que espera a que le escribas dentro de un documento.',
					'En 2026, el trabajo real con agentes ha dejado atrás el chat por página para pasar a agentes persistentes que guardan memoria y se ejecutan según horarios o eventos. Hoy la mayoría se reparte entre dos opciones incómodas: mantener un demonio local casero como OpenClaw en su equipo, o entregar archivos y credenciales a máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus. Cuando Manus tuvo que borrar meses de datos de usuarios durante el cierre de su compra por Meta en 2026, quedó a la vista el riesgo de dejar la memoria y los archivos de un agente en la máquina virtual de un proveedor.',
					'Noura integra agentes persistentes directamente en tu carpeta Markdown local con los Orbs. Un Orb es un archivo Markdown simple con instrucciones, guarda su memoria a largo plazo como Markdown junto a tus notas y corre bajo demanda, por horario o cuando ocurre un evento en el espacio de trabajo (por ejemplo, justo al terminar una transcripción de reunión).',
					'Las comprobaciones de permisos viven en el núcleo Rust en lugar de confiar en que el prompt se porte bien. Cada Orb corre bajo Grants firmados por dispositivo que limitan qué carpetas, herramientas y servidores de red puede tocar. Cuando una ejecución lee datos externos no confiables de la web, una edición compartida o la respuesta de una herramienta, Noura aplica la Regla de Dos y pausa llamadas salientes antes de que el texto de tu espacio salga de tu equipo. Los Orbs funcionan con claves API BYOK, inicio de sesión de ChatGPT Plus/Pro o modelos locales con Ollama, y los agentes de código externos pueden conectarse mediante noura mcp local sobre los mismos servicios en Rust o editar la carpeta directamente.',
				],
				figure: {
					src: '/screens/ai.webp',
					alt: 'Interfaz de chat IA y Orbs de Noura trabajando directamente sobre archivos Markdown locales bajo permisos explícitos',
					caption:
						'Los Orbs de Noura ejecutan rutinas programadas y por eventos directamente sobre tu carpeta Markdown, guardando memoria persistente en archivos simples bajo Grants firmados y comprobaciones de la Regla de Dos.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'encryption-pricing-and-platforms',
				heading:
					'Cifrado de extremo a extremo, precios en 2026 y plataformas',
				paragraphs: [
					'Craft protege los documentos sincronizados con TLS en tránsito y cifrado en reposo en servidores de AWS, respaldado por auditorías SOC 2 Tipo I y II. Craft aclara expresamente que no ofrece cifrado de extremo a extremo, lo que significa que sus servidores tienen capacidad técnica para leer el contenido almacenado. Noura cifra los bytes sincronizados en tu dispositivo antes de subirlos para que el servidor solo vea texto cifrado. Tanto la app de escritorio como el servidor oficial de sincronización de Noura son de código abierto bajo licencia MIT, así que puedes autoalojar la sincronización cifrada en SQLite o PostgreSQL sin costo de licencia.',
					'Los precios reflejan dos modelos distintos. El plan gratuito Starter de Craft te limita a 1500 bloques, 1 GB de almacenamiento, 1 espacio personal y 15 a 25 sesiones de IA de por vida. Quitar el tope de bloques exige Craft Plus a $10/mes mensual o $96/año ($8/mes anual) con bloques ilimitados, 10 espacios personales y 1 TB por espacio; Craft Family cuesta $18/mes o $180/año para hasta 6 cuentas, y Team arranca cerca de $5 a $6 por miembro al mes con un mínimo de 3 miembros (estudiantes y docentes tienen acceso a un plan Education gratuito).',
					'La aplicación de escritorio nativa en Rust de Noura es gratuita, MIT de código abierto e ilimitada sin conexión, sin tope de bloques ni cuenta obligatoria. Si quieres sincronización alojada con cifrado de extremo a extremo, Noura ofrece Gratis ($0, 100 MB, 1 espacio, hasta 4 miembros), Standard ($4/mes anual o $5 mensual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual o $10 mensual, 10 GB, 10 espacios, hasta 20 miembros), además del autoalojamiento gratuito bajo licencia MIT.',
					'La cobertura de plataformas marca una diferencia práctica hoy. Craft funciona en macOS, iOS, iPadOS, Windows, Web y (desde noviembre de 2025) Android, sin aplicación oficial de escritorio para Linux. Noura corre hoy de forma nativa en macOS, Windows y Linux, mientras que los clientes de iOS y Android siguen en la hoja de ruta.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa lado a lado: Noura vs. Craft',
				paragraphs: [
					'Ambas aplicaciones cuidan la velocidad nativa en escritorio y la comodidad diaria al escribir. Se separan en el formato de archivos, el cifrado, la licencia abierta, la extensibilidad y los agentes autónomos.',
				],
				table: {
					headers: ['Capacidad', 'Noura', 'Craft'],
					rows: [
						[
							'Licencia y código',
							'Código abierto MIT (app de escritorio y servidor de sincronización)',
							'Código cerrado, SaaS propietario',
						],
						[
							'Formato de almacenamiento',
							'Archivos Markdown (.md) simples en una carpeta; caché SQLite externa desechable',
							'Base en la nube propietaria; External Locations guarda JSON (no .md) con funciones recortadas',
						],
						[
							'Editores externos y Git',
							'Edición en vivo completa y diffs limpios en Git; los archivos sin cambios quedan idénticos byte por byte',
							'Sin edición en vivo de carpetas .md; exportar aplana tarjetas, estilos y Collections',
						],
						[
							'Cifrado y sincronización',
							'Sincronización E2EE alojada de conocimiento cero o servidor autoalojado MIT (SQLite/PostgreSQL)',
							'TLS en tránsito + cifrado AWS en reposo (SOC 2 Tipo I y II); sin E2EE',
						],
						[
							'Precios en 2026',
							'Escritorio gratis ilimitado; E2EE alojado $0 Gratis (100 MB), $4/mes anual Standard, $8/mes anual Plus; $0 autoalojado',
							'Starter $0 (1500 bloques, 1 GB); Plus $10/mes o $96/año (1 TB/espacio); Family $18/mes; Team ~$5–$6/miembro/mes (mín. 3); Education gratis',
						],
						[
							'Tareas, Proyectos y Calendario',
							'Plugins Wasm integrados: Tareas (Hoy, Próximos 7 días, Todas, Mis listas), Proyectos (Tablero, Lista, Archivos), Calendario',
							'Tareas, Notas diarias y Collections integradas (hasta ~1000 filas / 20 campos)',
						],
						[
							'Voz y transcripción',
							'Dictado y Transcripción de reuniones sin conexión integrados a Markdown',
							'Sin soporte integrado (requiere herramientas externas como Cleft, Ottex o Atajos)',
						],
						[
							'Extensibilidad',
							'Plugins WebAssembly aislados (SDK de Rust o TypeScript) bajo una misma frontera de capacidades',
							'Extensiones de terceros CraftX descontinuadas',
						],
						[
							'IA y agentes persistentes',
							'Chat IA integrado, noura mcp local y Orbs (memoria Markdown, horarios/eventos, Grants, Regla de Dos; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Craft Assistant dentro del documento (BYOK OpenAI/Anthropic, modelos locales, 15–25 sesiones Starter de por vida / 25–50 mes en Plus) + MCP remoto Streamable HTTP',
						],
						[
							'Publicación web y pizarras',
							'Enfoque local primero; sin publicación web visual ni pizarra integrada todavía',
							'Publicación web estética con dominio propio, tarjetas visuales y pizarras integradas',
						],
						[
							'Plataformas',
							'macOS, Windows y Linux nativos (iOS y Android en hoja de ruta)',
							'macOS, iOS, iPadOS, Windows, Web, Android (desde nov. 2025); sin app oficial para Linux',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Qué espacio encaja con tu forma de trabajar',
				paragraphs: [
					'Quédate con Craft si buscas páginas con acabado nativo de Apple, publicación web con dominio propio, pizarras integradas, Collections ligeras, 1 TB por espacio para documentos con muchos medios, plan Education gratuito o apps móviles en iOS, iPadOS y Android desde hoy.',
					'Elige Noura si quieres archivos Markdown simples en disco que funcionen directo con Git y otros editores, cifrado de extremo a extremo de conocimiento cero con autoalojamiento MIT opcional, una app de escritorio nativa para Linux, macOS y Windows sin tope de 1500 bloques, dictado y transcripción de reuniones sin conexión, plugins WebAssembly aislados y agentes Orbs persistentes trabajando con seguridad sobre tu propia carpeta.',
					'Para probar Noura con tus documentos actuales, exporta una carpeta o espacio de Craft como Markdown, abre esa carpeta directamente en Noura en macOS, Windows o Linux y activa solo los plugins que quieras en Ajustes > Complementos.',
				],
			},
		],
		takeaways: [
			'Craft mantiene los espacios estándar en una base de datos propietaria en la nube y escribe JSON en lugar de .md simples en External Locations; Noura guarda notas, tareas, proyectos, calendario, transcripciones y memoria de agentes como archivos Markdown normales en disco.',
			'Craft aclara que no ofrece cifrado de extremo a extremo, retiró los plugins CraftX y limita su plan gratuito a 1500 bloques; Noura es código abierto MIT en macOS, Windows y Linux con sincronización E2EE de conocimiento cero, autoalojamiento por $0, transcripción sin conexión y plugins WebAssembly aislados.',
			'Craft Assistant espera tus indicaciones dentro de un documento, mientras los Orbs de Noura se ejecutan por horario y eventos del espacio con memoria Markdown persistente, Grants firmados y comprobaciones de salida de la Regla de Dos.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Obsidian',
				href: '/es/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Notion',
				href: '/es/blog/noura-vs-notion/',
			},
			{
				label: 'Mejores alternativas a Obsidian',
				href: '/es/blog/best-obsidian-alternatives/',
			},
			{
				label: 'Mejores alternativas a Notion',
				href: '/es/blog/best-notion-alternatives/',
			},
		],
		faqs: [
			{
				question:
					'¿Craft guarda archivos Markdown simples en External Locations?',
				answer:
					'No. External Locations en Craft guarda los documentos como archivos JSON propios de Craft en vez de archivos .md simples, desactiva el uso compartido web y los comentarios, y recomienda usar un solo dispositivo para evitar conflictos de sincronización. Noura guarda cada nota, tarea, proyecto, evento de calendario y transcripción como Markdown simple directamente en tu carpeta.',
			},
			{
				question:
					'¿Craft ofrece cifrado de extremo a extremo como Noura?',
				answer:
					'No. Craft usa TLS en tránsito y cifrado en reposo en servidores de AWS con certificación SOC 2 Tipo I y II, y declara explícitamente que no ofrece cifrado de extremo a extremo. Noura cifra todos los bytes sincronizados en tu dispositivo antes de subirlos tanto en planes alojados como en el servidor autoalojado bajo licencia MIT.',
			},
			{
				question: '¿Puedo pasar mis documentos de Craft a Noura?',
				answer:
					'Sí. Exporta una carpeta o un espacio desde Craft como Markdown, descomprime los archivos en tu disco y abre esa carpeta directamente en Noura. El texto plano, encabezados, enlaces y estructura de carpetas pasan limpios; las tarjetas visuales, Collections y pizarras integradas de Craft se convierten a Markdown estándar al exportar.',
			},
			{
				question:
					'¿Cómo se comparan los Orbs de Noura con Craft Assistant y su MCP remoto?',
				answer:
					'Craft Assistant ayuda de forma interactiva dentro de los documentos abiertos (con claves BYOK de OpenAI/Anthropic, modelos locales y MCP remoto Streamable HTTP). Los Orbs de Noura son agentes persistentes definidos en Markdown que corren por horario o eventos del espacio, guardan memoria persistente en Markdown en tu carpeta y obedecen Grants y la Regla de Dos aplicados en tiempo de ejecución junto a noura mcp local.',
			},
			{
				question:
					'¿Qué plataformas admiten Craft y Noura en 2026?',
				answer:
					'Craft funciona en macOS, iOS, iPadOS, Windows, Web y Android (lanzado en noviembre de 2025), sin aplicación de escritorio oficial para Linux. Noura cuenta hoy con apps nativas en Rust para macOS, Windows y Linux, y las aplicaciones de iOS y Android están previstas en la hoja de ruta.',
			},
		],
	},
};
