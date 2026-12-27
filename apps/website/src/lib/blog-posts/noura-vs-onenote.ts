import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'noura-vs-onenote',
		title:
			'Noura vs. OneNote: Plain Markdown Files, E2EE Sync, and Orbs Beyond OneDrive Lock-In',
		metaTitle: 'Noura vs. OneNote: Plain Markdown, E2EE & Orbs | Noura',
		description:
			'Compare Noura and Microsoft OneNote on plain Markdown vs. .one and OneDrive lock-in, full E2EE sync, 2026 Microsoft 365 pricing, Linux support, and Orbs.',
		category: 'Comparison',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: 'December 20, 2026',
		readingTime: '9 min read',
		author: 'Noura Team',
		lead: 'Microsoft OneNote gives you a freeform canvas for stylus ink, sketches, and PDF printouts, bundled free with 5 GB of OneDrive and tied into Microsoft 365 and Purview compliance. That convenience comes with proprietary .one notebooks synced through OneDrive, no native Markdown support, no default end-to-end encryption, and no native Linux client. Noura keeps notes, tasks, projects, calendar entries, transcripts, and Orbs agents as plain Markdown files in one folder under the MIT license.',
		heroVisual: {
			src: '/blog/noura-vs-onenote.webp',
			alt: 'Noura vs. OneNote comparison graphic showing the Noura and OneNote app icons side by side',
			caption:
				'OneNote organizes freeform pages inside proprietary .one notebooks synced through OneDrive. Noura keeps your notes, calendar, tasks, projects, transcripts, and agent memory as plain Markdown files in one folder.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'onenote-canvas-and-walled-garden',
				heading: 'OneNote’s freeform canvas vs. the OneDrive walled garden',
				paragraphs: [
					'OneNote still owns a category most Markdown apps do not touch: freeform spatial pages. On an iPad with Apple Pencil or a Surface tablet, you can drop a PDF printout onto an infinite page, annotate it with ink, drag text boxes beside diagrams, and keep notebooks organized into color-coded sections. For schools and enterprises already paying for Microsoft 365, OneNote connects smoothly with Outlook, Teams, Copilot Notebooks, and Microsoft Purview compliance and retention controls.',
					'Microsoft has also cleaned up parts of its client lineup while trimming web extras. The legacy OneNote for Windows 10 UWP app reached end of support on October 14, 2025, leaving Windows users on the unified desktop OneNote client, and Microsoft retired Loop components in OneNote on the web in September 2026.',
					'The long-term trade-off is lock-in inside the .one format and OneDrive. OneNote has no native Markdown import or export; getting text out means exporting to PDF, Word (.docx), or Windows-only .onepkg archives. On macOS, consumer users cannot even create local-only notebooks outside OneDrive. When OneDrive hits a stuck sync state, sections can lock as read-only or split into conflict pages, and recent updates have layered Copilot Notebooks prompts across the interface. Linux still has no native desktop app at all.',
				],
				figure: {
					src: '/blog/apps/onenote.webp',
					alt: 'Microsoft OneNote macOS desktop interface showing the Office ribbon toolbar with Dictate, color-coded Work Notebook sections with a locked section, pages list, and a Bike Fix Day freeform canvas with handwritten ink and a bicycle drawing',
					caption:
						'Microsoft OneNote on macOS with its ribbon toolbar, color-coded notebook sections and pages panes, and a freeform canvas mixing highlighted text, ink, and artwork.',
					width: 1540,
					height: 985,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading: 'Plain Markdown files in one folder instead of .one notebooks',
				paragraphs: [
					'Noura stores every note, task, project brief, calendar entry, meeting transcript, and AI conversation as a plain .md file inside one folder on your drive. You never need OneDrive, a Microsoft account, or a format conversion step to read or back up your writing.',
					'Because the folder itself is canonical, VS Code, Neovim, Git, rsync, and local coding agents can read and edit your files directly on disk. Unchanged notes remain byte-for-byte identical when opened and closed, and stable object IDs survive moves and renames inside Noura, Finder, or your file manager.',
					'Noura uses SQLite for fast full-text search, strictly outside your workspace folder as a disposable cache. Delete every index.sqlite file on disk and Noura rebuilds the exact same state from your plain Markdown files.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Noura desktop workspace showing plain Markdown folders beside an open note in the native Rust editor',
					caption:
						'Every note, task, project brief, calendar item, and transcript in Noura maps to an ordinary Markdown file on your drive.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'calendar-tasks-and-offline-transcription',
				heading:
					'Native Calendar, Tasks, Projects, and offline transcription',
				paragraphs: [
					'OneNote relies on surrounding Microsoft apps to cover scheduling and project tracking. Flagging a line sends it to Outlook or Microsoft To Do, while Dictate and audio transcription route speech through Microsoft’s cloud services. Extending OneNote with custom local features is largely limited to Windows COM add-ins.',
					'Noura builds around a small native Rust core (egui via eframe) that handles local files, search, the WYSIWYG Markdown editor, and the local speech kernel. Every workflow beyond notes ships as an optional, replaceable WebAssembly plugin running inside Wasmtime on the exact same capability boundary available to third-party Rust and TypeScript plugins. Enable only what each folder needs in Settings > Plugins:',
				],
				bullets: [
					'Calendar renders interactive month, week, and day grids alongside your dated tasks without syncing through Outlook.',
					'Tasks provides Today, Next 7 days, All, and My lists views with due dates, priorities, and links straight into workspace notes.',
					'Projects organizes larger efforts across Board, List, and Files views stored in the same Markdown folder.',
					'Dictation and Meeting Transcription capture microphone or system audio locally offline and write clean Markdown transcripts straight into your folder with zero cloud upload.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura native Calendar plugin showing month and schedule views alongside workspace tasks inside the Rust desktop app',
					caption:
						'Noura Calendar runs as a first-party WebAssembly plugin with native desktop schedule grids backed by plain Markdown files.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-copilot-notebooks',
				heading: 'Local Orbs agents vs. Microsoft Copilot Notebooks',
				paragraphs: [
					'Microsoft wired Copilot directly into OneNote and bundled it into consumer Microsoft 365 plans, adding Copilot Notebooks to summarize sections, draft pages, and pull context from your Microsoft tenant. That works smoothly when your whole company already lives inside Microsoft 365, though every prompt runs on Microsoft’s cloud models inside Microsoft’s walled garden and adds interface clutter for people who just want a quiet notebook.',
					'In 2026, serious AI workflows have moved past single-page summaries toward long-running agents that keep memory and execute on schedules or events. Today most people face an awkward split: maintaining a DIY local daemon like OpenClaw on their own machine, or handing files and credentials to cloud VMs like Claude Duet, Grok Bot, Meta Muse, and Manus. When Manus had to wipe months of user data during its 2026 Meta acquisition unwind, it showed the risk of keeping persistent agent memory on a vendor virtual machine.',
					'Noura puts long-running agents directly on your local Markdown folder through Orbs. An Orb is a plain Markdown file containing instructions, saves its persistent memory as Markdown beside your notes, and triggers on demand, on a schedule, or when a workspace event fires (for instance, right after a meeting transcript finishes).',
					'Security checks live in the Rust runtime rather than trusting a prompt to obey rules. Each Orb runs under signed per-device Grants limiting which folders, tools, and network hosts it can reach. Whenever a run reads untrusted input from the web, a shared edit, or a tool response, Noura enforces the Rule of Two and pauses outbound calls before local workspace text can leave your machine. Orbs support BYOK API keys, ChatGPT Plus/Pro sign-in, and local Ollama models, while external tools can connect through local noura mcp or edit the Markdown folder directly.',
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
				heading: 'Encryption, 2026 Microsoft 365 pricing, and platform gaps',
				paragraphs: [
					'OneNote protects traffic with TLS and encrypts data at rest on Microsoft’s servers, with optional password protection on individual sections. Standard synced notebooks are not end-to-end encrypted by default: Microsoft manages the encryption keys on its cloud storage. Noura encrypts all synced workspace bytes on your device before upload so the sync server sees only ciphertext. Both Noura’s desktop app and its official sync server are MIT open source, so you can self-host encrypted sync on SQLite or PostgreSQL at zero license cost.',
					'OneNote’s entry price is attractive: the app itself is free and shares your free 5 GB OneDrive pool. Once screenshots, PDF printouts, or mail fill those 5 GB, or if you want Copilot enabled, Microsoft’s default 2026 consumer subscription is Microsoft 365 Personal at $9.99/mo or $99.99/yr (1 TB plus Copilot); the older $69.99/yr Classic plan without Copilot is hidden behind a manual downgrade in the account portal. Microsoft 365 Family costs $12.99/mo or $129.99/yr for up to 6 users, and Microsoft rolled out commercial M365 price increases effective July 1, 2026.',
					'Noura’s native Rust desktop app is free, MIT open source, and unlimited offline with no storage pool cap and no account required. If you want hosted end-to-end encrypted sync, Noura offers Free ($0, 100 MB, 1 workspace, up to 4 members), Standard ($4/mo billed yearly or $5 monthly, 1 GB, up to 20 members), and Plus ($8/mo yearly or $10 monthly, 10 GB, 10 workspaces, up to 20 members), alongside free MIT self-hosting.',
					'Platform support is a clear contrast today. OneNote runs on Windows, macOS, iOS, iPadOS, Android, and Web, with no native Linux desktop app. Noura runs natively on macOS, Windows, and Linux today, while iOS and Android clients remain ahead on the roadmap.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Side-by-side comparison: Noura vs. OneNote',
				paragraphs: [
					'OneNote works best as a freeform ink and media binder inside Microsoft 365. Noura gives you a local Markdown folder with zero-knowledge sync, native Linux support, offline transcription, and sandboxed Orbs agents.',
				],
				table: {
					headers: ['Capability', 'Noura', 'OneNote'],
					rows: [
						[
							'License & source',
							'MIT open source (desktop app and sync server)',
							'Closed source, proprietary Microsoft software',
						],
						[
							'Storage & export format',
							'Plain Markdown (.md) files in one folder; disposable external SQLite cache',
							'Proprietary .one format on OneDrive; no native Markdown import/export (PDF, .docx, Windows .onepkg)',
						],
						[
							'External editors & Git',
							'Full live editing and clean Git diffs; unchanged notes stay byte-for-byte identical',
							'No live plain-text folder editing; stuck OneDrive sync states can lock sections',
						],
						[
							'Encryption & sync',
							'Full zero-knowledge E2EE hosted sync or MIT self-hosted server (SQLite/PostgreSQL)',
							'Microsoft server-side encryption (Microsoft holds keys); optional password protection per section only',
						],
						[
							'2026 pricing',
							'Free unlimited desktop; hosted E2EE $0 Free (100 MB), $4/mo yr Standard, $8/mo yr Plus; $0 self-host',
							'Free app (5 GB shared OneDrive); M365 Personal $9.99/mo or $99.99/yr (Classic $69.99/yr via downgrade); Family $12.99/mo or $129.99/yr; commercial M365 hikes Jul 2026',
						],
						[
							'Stylus ink & freeform canvas',
							'Structured WYSIWYG Markdown editor; no freeform ink canvas',
							'Infinite freeform canvas with mature stylus/Apple Pencil ink and PDF printouts',
						],
						[
							'Tasks, Projects & Calendar',
							'Built-in Wasm plugins: Calendar, Tasks (Today, Next 7 days, All, My lists), Projects (Board, List, Files)',
							'To Do tags synced to Outlook / Microsoft To Do; relies on separate M365 apps for calendars and boards',
						],
						[
							'Voice & Transcription',
							'Built-in offline Dictation & Meeting Transcription into Markdown (zero cloud upload)',
							'Cloud-backed Dictate and audio recording; requires online Microsoft services for transcription',
						],
						[
							'Extensibility',
							'Sandboxed WebAssembly plugins (Rust or TypeScript SDK) toggled per folder',
							'Windows-focused COM add-ins; Loop components in OneNote web retired Sep 2026',
						],
						[
							'AI & long-running agents',
							'AI chat, local noura mcp, and Orbs (Markdown memory, schedules/events, Grants, Rule of Two; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Copilot & Copilot Notebooks inside Microsoft 365 cloud (requires M365 + Copilot entitlement)',
						],
						[
							'Platforms',
							'Native macOS, Windows, and Linux (iOS & Android on roadmap)',
							'Windows (unified client after Oct 2025 UWP EOL), macOS, iOS, iPadOS, Android, Web; no native Linux app',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Which workspace fits how you work',
				paragraphs: [
					'Stay with OneNote if handwritten stylus notes, freeform spatial layouts, annotated PDF printouts on iPad or Surface, mobile apps today, or Microsoft Purview enterprise compliance are essential to your daily work.',
					'Choose Noura if you prefer structured writing in plain Markdown files on disk, want full end-to-end encryption with optional MIT self-hosting, need a native Linux, macOS, and Windows desktop app without OneDrive sync lockups or bundled Copilot upgrades, want offline dictation and meeting transcription, or want persistent Orbs agents running safely on your own folder.',
					'To test Noura with notes from OneNote, export a section or key pages as Word (.docx) or HTML, convert them to Markdown (using Pandoc or an open-source OneNote-to-Markdown exporter), open that folder directly in Noura, and turn on Calendar, Tasks, Projects, Transcription, or AI in Settings > Plugins.',
				],
			},
		],
		takeaways: [
			'OneNote leads on stylus ink, freeform canvases, and Microsoft 365 / Purview integration, yet traps notebooks inside proprietary .one files on OneDrive with no native Markdown support, no default full E2EE, and no Linux desktop app.',
			'Noura is MIT open source on macOS, Windows, and Linux with unlimited local Markdown files, zero-knowledge E2EE sync starting at $0 (or free self-hosting), offline transcription, and sandboxed WebAssembly plugins.',
			'Instead of Copilot Notebooks locked to a Microsoft 365 bundle or hosted cloud VMs, Noura Orbs run scheduled and event-driven routines directly on your Markdown folder under signed Grants and Rule of Two checks.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Notion',
				href: '/blog/noura-vs-notion/',
			},
			{
				label: 'Noura vs. Obsidian',
				href: '/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Craft',
				href: '/blog/noura-vs-craft/',
			},
			{
				label: 'Best Notion alternatives',
				href: '/blog/best-notion-alternatives/',
			},
		],
		faqs: [
			{
				question: 'Does OneNote support native Markdown import or export?',
				answer:
					'No. OneNote stores notebooks in its proprietary .one format on OneDrive and exports only to PDF, Word (.docx), or Windows-only .onepkg archives. Moving OneNote pages to Noura requires exporting to .docx or HTML and converting to .md files before opening the folder in Noura.',
			},
			{
				question: 'Is OneNote end-to-end encrypted by default?',
				answer:
					'No. OneNote encrypts data in transit and on Microsoft’s servers, where Microsoft holds the keys, and only lets you password-protect individual sections manually. Noura encrypts all synced bytes on your device before upload on both its hosted plans and its MIT self-hosted sync server.',
			},
			{
				question: 'What happened to OneNote for Windows 10 and Loop components?',
				answer:
					'Microsoft ended support for the legacy OneNote for Windows 10 UWP app on October 14, 2025, consolidating Windows users onto the unified desktop OneNote client. Microsoft also retired Loop components inside OneNote on the web in September 2026.',
			},
			{
				question: 'How does 2026 Microsoft 365 pricing compare to Noura?',
				answer:
					'OneNote is free with a shared 5 GB OneDrive quota. Expanding to 1 TB with Copilot costs $9.99/mo or $99.99/yr on Microsoft 365 Personal ($69.99/yr Classic without Copilot requires a manual downgrade) and $12.99/mo or $129.99/yr on Family, with commercial M365 increases starting July 1, 2026. Noura’s MIT desktop app is free and unlimited offline, hosted E2EE sync runs $0 Free (100 MB), $4/mo yearly Standard, or $8/mo yearly Plus, and self-hosting costs $0.',
			},
			{
				question: 'Does OneNote have a native Linux desktop app?',
				answer:
					'No. On Linux, OneNote is only available through the browser or a PWA wrapper. Noura ships a native Rust desktop application for Linux alongside macOS and Windows today, with iOS and Android apps planned on the roadmap.',
			},
		],
	},
	fr: {
		slug: 'noura-vs-onenote',
		title:
			'Noura vs OneNote : fichiers Markdown, synchro E2EE et Orbs hors de OneDrive',
		metaTitle: 'Noura vs OneNote : Markdown, E2EE et Orbs | Noura',
		description:
			'Comparez Noura et Microsoft OneNote : fichiers Markdown contre carnets .one sur OneDrive, chiffrement E2EE, tarifs Microsoft 365 2026, Linux et Orbs.',
		category: 'Comparatif',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 décembre 2026',
		readingTime: '9 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Microsoft OneNote offre une toile libre très appréciée pour le stylet, les croquis et les impressions PDF, gratuite avec 5 Go de stockage OneDrive et reliée à Microsoft 365 ainsi qu’à la conformité Purview. En contrepartie, vos notes restent enfermées dans des carnets .one synchronisés sur OneDrive, sans Markdown natif, sans chiffrement de bout en bout par défaut et sans client Linux natif. Noura rassemble notes, tâches, projets, calendrier, transcriptions et agents Orbs en fichiers Markdown ordinaires dans un seul dossier sous licence MIT.',
		heroVisual: {
			src: '/blog/noura-vs-onenote.webp',
			alt: 'Visuel comparatif Noura et OneNote présentant les icônes des deux applications côte à côte',
			caption:
				'OneNote organise des pages libres dans des carnets .one propriétaires synchronisés par OneDrive. Noura garde vos notes, calendrier, tâches, projets, transcriptions et mémoire d’agents en fichiers Markdown dans un seul dossier.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'onenote-canvas-and-walled-garden',
				heading: 'La toile libre de OneNote face au jardin fermé de OneDrive',
				paragraphs: [
					'OneNote garde une longueur d’avance sur un terrain que peu d’applications Markdown couvrent : la page libre spatiale. Sur iPad avec Apple Pencil ou sur tablette Surface, vous pouvez déposer un PDF sur une toile infinie, l’annoter au stylet, placer des zones de texte à côté d’un schéma et classer vos carnets en sections colorées. Dans les écoles et les entreprises déjà équipées de Microsoft 365, OneNote s’intègre aussi directement avec Outlook, Teams, Copilot Notebooks et les règles de conformité Microsoft Purview.',
					'Microsoft a par ailleurs simplifié sa gamme tout en retirant certaines fonctions web. L’ancienne application OneNote pour Windows 10 (UWP) a atteint sa fin de support le 14 octobre 2025 au profit du client de bureau unifié, et Microsoft a retiré les composants Loop de OneNote sur le web en septembre 2026.',
					'La contrepartie tient au verrouillage autour du format .one et de OneDrive. OneNote ne prend en charge ni l’import ni l’export Markdown natif : sortir vos contenus passe par des exports PDF, Word (.docx) ou des archives .onepkg réservées à Windows. Sur macOS, les comptes personnels ne peuvent même pas créer de carnets purement locaux hors OneDrive. Quand la synchronisation OneDrive se bloque, des sections passent en lecture seule ou génèrent des pages en conflit, pendant que les mises à jour récentes ajoutent des modules Copilot Notebooks dans l’interface. Sur Linux, aucune application native n’existe.',
				],
				figure: {
					src: '/blog/apps/onenote.webp',
					alt: 'Interface macOS de Microsoft OneNote affichant le ruban Office avec le bouton Dictate, les sections colorées du carnet Work Notebook dont une section verrouillée, la liste de pages et la toile libre Bike Fix Day avec encre manuscrite et dessin de vélo',
					caption:
						'Microsoft OneNote sur macOS avec son ruban d’outils, ses colonnes de sections colorées et de pages, et une toile libre mêlant texte surligné, écriture manuscrite et illustration.',
					width: 1540,
					height: 985,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading: 'Des fichiers Markdown ordinaires plutôt que des carnets .one',
				paragraphs: [
					'Noura enregistre chaque note, tâche, fiche de projet, entrée de calendrier, transcription de réunion et conversation IA dans un fichier .md ordinaire au sein d’un seul dossier sur votre disque. Aucun compte Microsoft, aucun stockage OneDrive et aucune étape de conversion ne sont nécessaires pour lire ou sauvegarder vos textes.',
					'Comme le dossier sur disque fait foi, VS Code, Neovim, Git, rsync et vos agents de code locaux lisent et modifient vos fichiers directement. Les notes inchangées restent identiques octet pour octet à l’ouverture et à la fermeture, et des identifiants stables survivent aux déplacements et renommages dans Noura, le Finder ou votre explorateur de fichiers.',
					'Noura utilise SQLite pour la recherche plein texte, strictement hors du dossier de travail comme simple cache jetable. Supprimez chaque fichier index.sqlite sur votre disque et Noura reconstruit exactement le même état à partir de vos fichiers Markdown.',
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
				id: 'calendar-tasks-and-offline-transcription',
				heading:
					'Calendrier, Tâches, Projets natifs et transcription hors ligne',
				paragraphs: [
					'OneNote s’appuie sur les autres outils Microsoft pour gérer l’agenda et les projets. Marquer une ligne l’envoie vers Outlook ou Microsoft To Do, tandis que Dictate et la transcription audio passent par les serveurs cloud de Microsoft. Étendre OneNote localement se limite presque aux compléments COM sous Windows.',
					'Noura repose sur un noyau Rust natif léger (construit avec egui via eframe) qui gère les fichiers locaux, la recherche, l’éditeur Markdown visuel et le moteur vocal local. Chaque module au-delà des notes est une extension WebAssembly optionnelle et remplaçable dans Wasmtime, sur la même frontière de permissions que les extensions tierces écrites en Rust ou en TypeScript. Activez uniquement ce qui sert dossier par dossier dans Réglages > Extensions :',
				],
				bullets: [
					'Calendrier affiche des grilles interactives mois, semaine et jour avec vos tâches datées sans dépendre d’Outlook.',
					'Tâches propose les vues Aujourd’hui (Today), 7 prochains jours (Next 7 days), Toutes (All) et Mes listes (My lists) avec échéances, priorités et liens directs vers vos notes.',
					'Projets organise vos chantiers en vues Tableau (Board), Liste (List) et Fichiers (Files) enregistrées dans le même dossier Markdown.',
					'Dictée et Transcription de réunions captent le micro ou l’audio système hors ligne sur votre ordinateur et écrivent directement une transcription Markdown propre dans votre dossier, sans envoi vers un nuage.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Extension native Calendrier de Noura affichant la grille mensuelle et l’horaire avec les tâches du dossier dans l’application Rust',
					caption:
						'Noura Calendrier fonctionne comme une extension WebAssembly intégrée avec une grille d’horaire native adossée à des fichiers Markdown.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-copilot-notebooks',
				heading: 'Des agents locaux (Orbs) face à Microsoft Copilot Notebooks',
				paragraphs: [
					'Microsoft a intégré Copilot directement dans OneNote et dans les abonnements Microsoft 365 grand public, en ajoutant Copilot Notebooks pour résumer des sections, rédiger des pages et puiser dans le contexte de votre locataire Microsoft. Cela fonctionne bien pour une organisation déjà tout-Microsoft, mais chaque requête passe par les modèles cloud de Microsoft dans son écosystème fermé tout en chargeant l’interface pour qui veut simplement un carnet calme.',
					'En 2026, les usages avancés de l’IA ont dépassé les résumés de page pour passer à des agents persistants qui gardent une mémoire et tournent selon un horaire ou un événement. Beaucoup se retrouvent partagés entre deux options lourdes : maintenir un démon local bricolé comme OpenClaw sur leur poste, ou confier fichiers et identifiants à des machines virtuelles hébergées comme Claude Duet, Grok Bot, Meta Muse ou Manus. En 2026, la suppression de mois de données utilisateurs chez Manus lors du dénouement de son rachat par Meta a rappelé le danger de laisser la mémoire d’un agent sur la VM d’un fournisseur.',
					'Noura place des agents durables directement sur votre dossier Markdown local grâce aux Orbs. Un Orb est un fichier Markdown ordinaire contenant ses consignes, enregistre sa mémoire persistante en Markdown à côté de vos notes et se lance à la demande, selon un calendrier ou sur un événement du dossier (par exemple dès la fin d’une transcription de réunion).',
					'Les vérifications de sécurité résident dans le noyau Rust plutôt que dans un prompt. Chaque Orb obéit à des autorisations signées par appareil (Grants) qui bornent les dossiers, outils et hôtes réseau accessibles. Dès qu’une exécution lit une entrée externe non fiable (web, édition partagée ou retour d’outil), Noura applique la règle de deux (Rule of Two) et suspend tout appel sortant avant qu’un texte de votre dossier ne quitte la machine. Les Orbs fonctionnent avec vos clés API (BYOK), une connexion ChatGPT Plus/Pro ou des modèles locaux Ollama, et des outils externes peuvent aussi se brancher en local via noura mcp ou modifier directement le dossier Markdown.',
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
				heading: 'Chiffrement, tarifs Microsoft 365 en 2026 et écarts de plateformes',
				paragraphs: [
					'OneNote sécurise les échanges par TLS et chiffre les données au repos sur les serveurs Microsoft, avec une protection par mot de passe en option sur des sections précises. Les carnets synchronisés standards ne sont pas chiffrés de bout en bout par défaut : Microsoft conserve la maîtrise des clés sur son stockage cloud. Noura chiffre chaque octet synchronisé sur votre appareil avant l’envoi, afin que le serveur ne voie que des données chiffrées. L’application de bureau et le serveur officiel sont tous deux publiés sous licence MIT, ce qui permet d’auto-héberger la synchronisation chiffrée sur SQLite ou PostgreSQL gratuitement.',
					'Le prix d’entrée de OneNote est généreux : l’application est gratuite et partage votre quota gratuit de 5 Go sur OneDrive. Dès que captures, PDF et courriels remplissent ces 5 Go, ou pour activer Copilot, l’offre grand public standard en 2026 est Microsoft 365 Personnel à 9,99 $/mois ou 99,99 $/an (1 To avec Copilot) ; l’ancien forfait Classic à 69,99 $/an sans Copilot n’est accessible qu’en rétrogradant manuellement depuis le portail de compte. Microsoft 365 Famille coûte 12,99 $/mois ou 129,99 $/an jusqu’à 6 personnes, et Microsoft a appliqué des hausses sur les licences Microsoft 365 commerciales le 1er juillet 2026.',
					'L’application de bureau Rust de Noura est gratuite, libre sous licence MIT et illimitée hors ligne, sans quota partagé ni compte obligatoire. Pour la synchronisation chiffrée hébergée, Noura propose Gratuit (0 $, 100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois en annuel ou 5 $/mois mensuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel ou 10 $/mois mensuel, 10 Go, 10 espaces, jusqu’à 20 membres), en plus de l’auto-hébergement MIT gratuit.',
					'Côté plateformes, le contraste est net aujourd’hui. OneNote fonctionne sur Windows, macOS, iOS, iPadOS, Android et le Web, sans application de bureau Linux native. Noura tourne nativement sur macOS, Windows et Linux dès aujourd’hui, tandis que les clients iOS et Android suivent sur la feuille de route.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparatif côte à côte : Noura vs OneNote',
				paragraphs: [
					'OneNote convient surtout comme classeur libre pour l’encre et les médias dans Microsoft 365. Noura s’adresse à celles et ceux qui veulent un dossier Markdown local, une synchronisation zéro-connaissance, un client Linux natif, la transcription hors ligne et des agents Orbs isolés.',
				],
				table: {
					headers: ['Critère', 'Noura', 'OneNote'],
					rows: [
						[
							'Licence et code source',
							'Licence MIT libre (application de bureau et serveur de synchro)',
							'Code fermé, logiciel propriétaire Microsoft',
						],
						[
							'Format de stockage et d’export',
							'Fichiers Markdown (.md) dans un dossier ; cache SQLite externe jetable',
							'Format .one propriétaire sur OneDrive ; aucun import/export Markdown natif (PDF, .docx, .onepkg Windows)',
						],
						[
							'Éditeurs externes et Git',
							'Édition directe et diffs Git propres ; notes inchangées identiques octet pour octet',
							'Pas d’édition directe en texte brut ; les blocages OneDrive peuvent verrouiller des sections',
						],
						[
							'Chiffrement et synchro',
							'Synchro E2EE complète hébergée ou serveur MIT auto-hébergé (SQLite/PostgreSQL)',
							'Chiffrement serveur Microsoft (clés détenues par Microsoft) ; mot de passe optionnel par section uniquement',
						],
						[
							'Tarifs 2026',
							'Bureau gratuit illimité ; E2EE hébergée dès 0 $ (100 Mo), 4 $/mois an Standard, 8 $/mois an Plus ; 0 $ auto-hébergé',
							'App gratuite (5 Go OneDrive partagés) ; M365 Personnel 9,99 $/mois ou 99,99 $/an (Classic 69,99 $/an via rétrogradation) ; Famille 12,99 $/mois ou 129,99 $/an ; hausses M365 pro juil. 2026',
						],
						[
							'Stylet et toile libre',
							'Éditeur Markdown visuel structuré ; pas de toile libre au stylet',
							'Toile libre infinie avec prise en charge mûre du stylet / Apple Pencil et impressions PDF',
						],
						[
							'Tâches, Projets et Calendrier',
							'Extensions Wasm natives : Calendrier, Tâches (Aujourd’hui, 7 prochains jours, Toutes, Mes listes), Projets (Tableau, Liste, Fichiers)',
							'Balises de tâches reliées à Outlook / Microsoft To Do ; dépend d’autres apps M365 pour agenda et tableaux',
						],
						[
							'Voix et transcription',
							'Dictée et Transcription de réunions hors ligne intégrées vers Markdown (zéro envoi cloud)',
							'Dictate et transcription adossés au nuage Microsoft (connexion requise)',
						],
						[
							'Extensibilité',
							'Extensions WebAssembly isolées (SDK Rust ou TypeScript) activables par dossier',
							'Compléments COM centrés sur Windows ; composants Loop dans OneNote web retirés en sept. 2026',
						],
						[
							'IA et agents durables',
							'Chat IA, noura mcp local et Orbs (mémoire Markdown, horaires/événements, Grants, règle de deux ; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Copilot et Copilot Notebooks dans le cloud Microsoft 365 (licence M365 + Copilot requise)',
						],
						[
							'Plateformes',
							'macOS, Windows et Linux natifs (iOS et Android sur la feuille de route)',
							'Windows (client unifié après fin de support UWP oct. 2025), macOS, iOS, iPadOS, Android, Web ; aucune app Linux native',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Lequel choisir selon votre façon de travailler',
				paragraphs: [
					'Gardez OneNote si la prise de notes manuscrites au stylet, la mise en page libre, l’annotation de PDF sur iPad ou Surface, les applications mobiles dès aujourd’hui ou la conformité d’entreprise Microsoft Purview sont au cœur de votre quotidien.',
					'Choisissez Noura si vous préférez écrire des notes structurées en fichiers Markdown ordinaires sur disque, si vous voulez un chiffrement de bout en bout complet avec auto-hébergement MIT possible, si vous cherchez une application native Linux, macOS et Windows sans blocages OneDrive ni offres Copilot imposées, ou si vous voulez la transcription hors ligne et des agents Orbs exécutés en sécurité sur votre dossier.',
					'Pour essayer Noura avec vos notes OneNote, exportez une section ou quelques pages clés en Word (.docx) ou HTML, convertissez-les en Markdown (avec Pandoc ou un script libre d’export OneNote vers Markdown), ouvrez ce dossier directement dans Noura puis activez Calendrier, Tâches, Projets, Transcription ou IA dans Réglages > Extensions.',
				],
			},
		],
		takeaways: [
			'OneNote domine sur l’encre au stylet, les toiles libres et l’intégration Microsoft 365 / Purview, mais enferme vos carnets au format .one sur OneDrive sans Markdown natif, sans E2EE complet par défaut et sans application Linux native.',
			'Noura est libre sous licence MIT sur macOS, Windows et Linux avec des fichiers Markdown illimités, une synchro E2EE dès 0 $ (ou auto-hébergement gratuit), la transcription hors ligne et des extensions WebAssembly isolées.',
			'Au lieu de Copilot Notebooks liés à un forfait Microsoft 365 ou d’agents sur VM hébergée, les Orbs de Noura exécutent des routines planifiées ou déclenchées directement sur votre dossier Markdown avec Grants signés et règle de deux.',
		],
		relatedLinks: [
			{
				label: 'Noura vs Notion',
				href: '/fr/blog/noura-vs-notion/',
			},
			{
				label: 'Noura vs Obsidian',
				href: '/fr/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs Craft',
				href: '/fr/blog/noura-vs-craft/',
			},
			{
				label: 'Meilleures alternatives à Notion',
				href: '/fr/blog/best-notion-alternatives/',
			},
		],
		faqs: [
			{
				question:
					'OneNote prend-il en charge l’import ou l’export Markdown natif ?',
				answer:
					'Non. OneNote enregistre les carnets au format propriétaire .one sur OneDrive et n’exporte qu’en PDF, Word (.docx) ou archive .onepkg sous Windows. Transférer vos pages vers Noura passe par un export .docx ou HTML converti en fichiers .md avant d’ouvrir le dossier dans Noura.',
			},
			{
				question: 'OneNote est-il chiffré de bout en bout par défaut ?',
				answer:
					'Non. OneNote chiffre les échanges en transit et les données sur les serveurs Microsoft, qui détient les clés, et permet seulement de protéger manuellement des sections par mot de passe. Noura chiffre tous les octets synchronisés sur votre appareil avant l’envoi, tant sur ses forfaits hébergés que sur son serveur auto-hébergé sous licence MIT.',
			},
			{
				question:
					'Qu’est-il advenu de OneNote pour Windows 10 et des composants Loop ?',
				answer:
					'Microsoft a mis fin au support de l’ancienne application OneNote pour Windows 10 (UWP) le 14 octobre 2025 pour regrouper les utilisateurs Windows sur le client de bureau unifié. Microsoft a également retiré les composants Loop dans OneNote sur le web en septembre 2026.',
			},
			{
				question:
					'Comment les tarifs Microsoft 365 de 2026 se comparent-ils à Noura ?',
				answer:
					'OneNote est gratuit avec 5 Go de stockage OneDrive partagé. Passer à 1 To avec Copilot coûte 9,99 $/mois ou 99,99 $/an sur Microsoft 365 Personnel (le forfait Classic à 69,99 $/an sans Copilot demande une rétrogradation manuelle) et 12,99 $/mois ou 129,99 $/an en Famille, avec des hausses commerciales M365 entrées en vigueur le 1er juillet 2026. L’application de bureau MIT de Noura est gratuite et illimitée hors ligne ; la synchro E2EE hébergée coûte 0 $ en Gratuit (100 Mo), 4 $/mois annuel en Standard ou 8 $/mois annuel en Plus, et l’auto-hébergement coûte 0 $.',
			},
			{
				question: 'OneNote dispose-t-il d’une application Linux native ?',
				answer:
					'Non. Sous Linux, OneNote n’est accessible que depuis un navigateur web ou une PWA. Noura fournit dès aujourd’hui une application de bureau native en Rust pour Linux ainsi que macOS et Windows, avec les applications iOS et Android prévues sur la feuille de route.',
			},
		],
	},
	es: {
		slug: 'noura-vs-onenote',
		title:
			'Noura vs. OneNote: archivos Markdown, cifrado E2EE y Orbs fuera de OneDrive',
		metaTitle: 'Noura vs. OneNote: Markdown, E2EE y Orbs | Noura',
		description:
			'Compara Noura y Microsoft OneNote: Markdown simple frente a archivos .one en OneDrive, cifrado E2EE completo, precios de Microsoft 365 en 2026, Linux y Orbs.',
		category: 'Comparativa',
		publishedAt: '2026-12-20',
		updatedAt: '2026-12-20',
		publishedLabel: '20 de diciembre de 2026',
		readingTime: '9 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Microsoft OneNote te da un lienzo libre para lápiz óptico, bocetos e impresiones PDF, gratuito con 5 GB de OneDrive e integrado con Microsoft 365 y el cumplimiento de Purview. Esa comodidad viene acompañada de libretas propietarias .one sincronizadas mediante OneDrive, sin soporte nativo de Markdown, sin cifrado de extremo a extremo por defecto y sin cliente nativo para Linux. Noura guarda notas, tareas, proyectos, calendario, transcripciones y agentes Orbs como archivos Markdown simples en una carpeta bajo licencia MIT.',
		heroVisual: {
			src: '/blog/noura-vs-onenote.webp',
			alt: 'Gráfico comparativo de Noura y OneNote mostrando los iconos de ambas aplicaciones lado a lado',
			caption:
				'OneNote organiza páginas libres dentro de libretas .one propietarias sincronizadas por OneDrive. Noura guarda notas, calendario, tareas, proyectos, transcripciones y memoria de agentes como archivos Markdown simples en una carpeta.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'onenote-canvas-and-walled-garden',
				heading:
					'El lienzo libre de OneNote frente al ecosistema cerrado de OneDrive',
				paragraphs: [
					'OneNote sigue dominando un terreno que la mayoría de las apps Markdown no tocan: las páginas espaciales libres. En un iPad con Apple Pencil o una tableta Surface puedes soltar un PDF en un lienzo infinito, anotarlo a mano, arrastrar cuadros de texto junto a diagramas y organizar libretas en secciones con colores. Para centros educativos y empresas que ya pagan Microsoft 365, OneNote encaja sin fricción con Outlook, Teams, Copilot Notebooks y las políticas de cumplimiento y retención de Microsoft Purview.',
					'Microsoft también ordenó parte de sus clientes mientras recortaba añadidos web. La antigua aplicación OneNote para Windows 10 (UWP) llegó al fin de soporte el 14 de octubre de 2025, dejando a los usuarios de Windows en el cliente de escritorio unificado, y en septiembre de 2026 Microsoft retiró los componentes Loop en OneNote para la web.',
					'El costo a largo plazo es quedar atado al formato .one y a OneDrive. OneNote carece de importación o exportación nativa a Markdown; sacar tus textos exige exportar a PDF, Word (.docx) o archivos .onepkg exclusivos de Windows. En macOS, las cuentas personales ni siquiera pueden crear libretas locales fuera de OneDrive. Cuando OneDrive se atasca sincronizando, algunas secciones quedan en solo lectura o se dividen en páginas en conflicto, mientras las últimas actualizaciones han llenado la interfaz con avisos de Copilot Notebooks. En Linux sigue sin existir aplicación nativa de escritorio.',
				],
				figure: {
					src: '/blog/apps/onenote.webp',
					alt: 'Interfaz de escritorio de Microsoft OneNote en macOS mostrando la cinta de Office con Dictar, las secciones con colores de Work Notebook incluida una bloqueada, la lista de páginas y un lienzo libre Bike Fix Day con tinta manuscrita y un dibujo de bicicleta',
					caption:
						'Microsoft OneNote en macOS con su cinta de herramientas, columnas de secciones por colores y páginas, y un lienzo libre que combina texto resaltado, escritura a mano e ilustraciones.',
					width: 1540,
					height: 985,
				},
			},
			{
				id: 'plain-markdown-ownership',
				heading:
					'Archivos Markdown simples en una carpeta en lugar de libretas .one',
				paragraphs: [
					'Noura guarda cada nota, tarea, ficha de proyecto, evento de calendario, transcripción de reunión y conversación de IA como un archivo .md normal dentro de una carpeta en tu disco. Nunca necesitas OneDrive, una cuenta de Microsoft ni pasos de conversión para leer o respaldar lo que escribes.',
					'Como la carpeta en sí es la fuente oficial, VS Code, Neovim, Git, rsync y tus agentes de código locales leen y editan los archivos directamente en disco. Las notas sin cambios permanecen idénticas byte por byte al abrirse y cerrarse, y los identificadores estables sobreviven a movimientos y renombrados dentro de Noura, Finder o tu gestor de archivos.',
					'Noura usa SQLite para búsqueda rápida de texto completo, pero estrictamente fuera de tu carpeta de trabajo como caché desechable. Borra cada archivo index.sqlite del disco y Noura reconstruye el mismo estado a partir de tus archivos Markdown.',
				],
				figure: {
					src: '/screens/files.webp',
					alt: 'Espacio de trabajo de escritorio de Noura mostrando carpetas Markdown simples junto a una nota abierta en el editor nativo en Rust',
					caption:
						'Cada nota, tarea, ficha de proyecto, elemento de calendario y transcripción en Noura corresponde a un archivo Markdown normal en tu disco.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'calendar-tasks-and-offline-transcription',
				heading:
					'Calendario, Tareas, Proyectos y transcripción sin conexión nativos',
				paragraphs: [
					'OneNote depende de otras aplicaciones de Microsoft para cubrir agenda y seguimiento de proyectos. Marcar una línea la envía a Outlook o Microsoft To Do, mientras Dictar y la transcripción de audio envían tu voz a los servidores en la nube de Microsoft. Extender OneNote con funciones locales personalizadas se reduce casi por completo a complementos COM para Windows.',
					'Noura parte de un núcleo nativo compacto en Rust (egui sobre eframe) encargado de los archivos locales, la búsqueda, el editor Markdown WYSIWYG y el motor de voz local. Cada flujo adicional viene como un plugin WebAssembly opcional y reemplazable dentro de Wasmtime, en la misma frontera de capacidades abierta a plugins de terceros en Rust y TypeScript. Activa solo lo que cada carpeta requiera en Ajustes > Complementos:',
				],
				bullets: [
					'Calendario muestra cuadrículas interactivas de mes, semana y día junto a tus tareas con fecha, sin sincronizar mediante Outlook.',
					'Tareas ofrece vistas de Hoy, Próximos 7 días, Todas y Mis listas con fechas límite, prioridades y enlaces directos hacia las notas del espacio.',
					'Proyectos organiza esfuerzos más amplios en vistas de Tablero, Lista y Archivos dentro de la misma carpeta Markdown.',
					'Dictado y Transcripción de reuniones capturan el micrófono o el audio del sistema localmente sin conexión y escriben transcripciones Markdown limpias directo en tu carpeta, sin subir nada a la nube.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Plugin nativo de Calendario en Noura mostrando vistas mensuales y de agenda junto a las tareas del espacio en la app de escritorio en Rust',
					caption:
						'Calendario de Noura corre como plugin WebAssembly oficial con vistas de agenda nativas respaldadas por archivos Markdown simples.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'orbs-vs-copilot-notebooks',
				heading:
					'Agentes locales Orbs frente a Microsoft Copilot Notebooks',
				paragraphs: [
					'Microsoft conectó Copilot directamente en OneNote y lo incluyó en los planes de consumo de Microsoft 365, sumando Copilot Notebooks para resumir secciones, redactar borradores y tomar contexto de tu inquilino de Microsoft. Encaja bien cuando toda tu empresa vive dentro de Microsoft 365, pero cada consulta corre en modelos en la nube dentro del ecosistema cerrado de Microsoft y recarga la pantalla para quien solo busca un cuaderno tranquilo.',
					'En 2026, los flujos serios con IA han pasado de resúmenes por página a agentes persistentes que conservan memoria y se ejecutan según horarios o eventos. Hoy mucha gente se enfrenta a una elección incómoda: mantener un demonio local casero como OpenClaw en su propio equipo, o entregar archivos y credenciales a máquinas virtuales en la nube como Claude Duet, Grok Bot, Meta Muse y Manus. Cuando Manus tuvo que borrar meses de datos de usuarios durante el cierre de su adquisición por Meta en 2026, quedó expuesto el riesgo de guardar la memoria persistente de un agente en la máquina virtual de un tercero.',
					'Noura coloca agentes persistentes directo sobre tu carpeta Markdown local con los Orbs. Un Orb es un archivo Markdown simple con instrucciones, guarda su memoria persistente como Markdown junto a tus notas y se dispara bajo demanda, por horario o ante un evento del espacio (por ejemplo, apenas concluye una transcripción de reunión).',
					'Las comprobaciones de seguridad viven en el entorno en Rust en vez de confiar en que un prompt siga las reglas. Cada Orb corre bajo Grants firmados por dispositivo que limitan carpetas, herramientas y servidores de red accesibles. Cada vez que una ejecución lee entradas externas no confiables de la web, una edición compartida o la respuesta de una herramienta, Noura aplica la Regla de Dos y pausa llamadas salientes antes de que el texto local salga de tu equipo. Los Orbs admiten claves API BYOK, inicio de sesión de ChatGPT Plus/Pro y modelos locales con Ollama, mientras las herramientas externas pueden conectarse vía noura mcp local o editar directamente la carpeta Markdown.',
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
					'Cifrado, precios de Microsoft 365 en 2026 y brechas de plataforma',
				paragraphs: [
					'OneNote protege el tráfico con TLS y cifra los datos en reposo en servidores de Microsoft, con contraseña opcional para secciones individuales. Las libretas sincronizadas estándar no cuentan con cifrado de extremo a extremo por defecto: Microsoft administra las claves en su almacenamiento en la nube. Noura cifra todos los bytes sincronizados en tu dispositivo antes de subirlos para que el servidor solo vea texto cifrado. Tanto la app de escritorio como el servidor oficial de sincronización de Noura son de código abierto MIT, así que puedes autoalojar sincronización cifrada en SQLite o PostgreSQL sin costo de licencia.',
					'El precio de entrada de OneNote resulta atractivo: la aplicación es gratuita y comparte tu cuota libre de 5 GB en OneDrive. En cuanto las capturas, impresiones PDF o correos llenan esos 5 GB, o si quieres Copilot activado, la suscripción personal predeterminada en 2026 es Microsoft 365 Personal a $9.99/mes o $99.99/año (1 TB más Copilot); el plan Classic anterior de $69.99/año sin Copilot queda oculto tras un cambio manual en el portal de cuenta. Microsoft 365 Family cuesta $12.99/mes o $129.99/año para hasta 6 usuarios, y Microsoft aplicó subidas de precios comerciales de M365 a partir del 1 de julio de 2026.',
					'La aplicación nativa en Rust de Noura es gratuita, MIT de código abierto e ilimitada sin conexión, sin tope compartido de almacenamiento ni cuenta obligatoria. Si deseas sincronización alojada con cifrado E2EE, Noura ofrece Gratis ($0, 100 MB, 1 espacio, hasta 4 miembros), Standard ($4/mes anual o $5 mensual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual o $10 mensual, 10 GB, 10 espacios, hasta 20 miembros), junto al autoalojamiento gratuito bajo licencia MIT.',
					'El soporte de plataformas marca un contraste claro hoy. OneNote corre en Windows, macOS, iOS, iPadOS, Android y Web, sin aplicación de escritorio nativa para Linux. Noura funciona de forma nativa en macOS, Windows y Linux hoy, mientras los clientes de iOS y Android siguen en la hoja de ruta.',
				],
			},
			{
				id: 'comparison-table',
				heading: 'Comparativa lado a lado: Noura vs. OneNote',
				paragraphs: [
					'OneNote funciona mejor como carpeta de tinta libre y multimedia dentro de Microsoft 365. Noura te ofrece una carpeta Markdown local con sincronización de conocimiento cero, soporte nativo en Linux, transcripción sin conexión y agentes Orbs aislados.',
				],
				table: {
					headers: ['Capacidad', 'Noura', 'OneNote'],
					rows: [
						[
							'Licencia y código',
							'Código abierto MIT (app de escritorio y servidor de sincronización)',
							'Código cerrado, software propietario de Microsoft',
						],
						[
							'Almacenamiento y exportación',
							'Archivos Markdown (.md) simples en una carpeta; caché SQLite externa desechable',
							'Formato propietario .one en OneDrive; sin importación/exportación Markdown nativa (PDF, .docx, .onepkg en Windows)',
						],
						[
							'Editores externos y Git',
							'Edición en vivo completa y diffs limpios en Git; las notas sin cambios quedan idénticas byte por byte',
							'Sin edición en vivo de carpetas de texto plano; bloqueos de sincronización en OneDrive pueden dejar secciones en solo lectura',
						],
						[
							'Cifrado y sincronización',
							'E2EE completo de conocimiento cero alojado o servidor autoalojado MIT (SQLite/PostgreSQL)',
							'Cifrado del lado del servidor de Microsoft (Microsoft gestiona las claves); contraseña opcional solo por sección',
						],
						[
							'Precios en 2026',
							'Escritorio gratis ilimitado; E2EE alojado $0 Gratis (100 MB), $4/mes anual Standard, $8/mes anual Plus; $0 autoalojado',
							'App gratuita (5 GB compartidos en OneDrive); M365 Personal $9.99/mes o $99.99/año (Classic $69.99/año al bajar de plan); Family $12.99/mes o $129.99/año; subidas comerciales M365 jul. 2026',
						],
						[
							'Tinta con lápiz y lienzo libre',
							'Editor Markdown WYSIWYG estructurado; sin lienzo de tinta libre',
							'Lienzo libre infinito con escritura madura en lápiz óptico/Apple Pencil e impresiones PDF',
						],
						[
							'Tareas, Proyectos y Calendario',
							'Plugins Wasm integrados: Calendario, Tareas (Hoy, Próximos 7 días, Todas, Mis listas), Proyectos (Tablero, Lista, Archivos)',
							'Etiquetas de tareas sincronizadas con Outlook / Microsoft To Do; depende de otras apps M365 para calendarios y tableros',
						],
						[
							'Voz y transcripción',
							'Dictado y Transcripción de reuniones sin conexión a Markdown (sin subir a la nube)',
							'Dictar y grabación en la nube; requiere servicios de Microsoft en línea para transcribir',
						],
						[
							'Extensibilidad',
							'Plugins WebAssembly aislados (SDK de Rust o TypeScript) activables por carpeta',
							'Complementos COM centrados en Windows; componentes Loop en OneNote web retirados en sep. 2026',
						],
						[
							'IA y agentes persistentes',
							'Chat IA, noura mcp local y Orbs (memoria Markdown, horarios/eventos, Grants, Regla de Dos; BYOK, ChatGPT Plus/Pro, Ollama)',
							'Copilot y Copilot Notebooks dentro de la nube Microsoft 365 (requiere licencia M365 + Copilot)',
						],
						[
							'Plataformas',
							'macOS, Windows y Linux nativos (iOS y Android en hoja de ruta)',
							'Windows (cliente unificado tras fin de UWP en oct. 2025), macOS, iOS, iPadOS, Android, Web; sin app nativa para Linux',
						],
					],
				},
			},
			{
				id: 'when-to-choose-each',
				heading: 'Qué espacio encaja con tu forma de trabajar',
				paragraphs: [
					'Quédate con OneNote si las notas a mano con lápiz óptico, la composición espacial libre, las impresiones PDF anotadas en iPad o Surface, las aplicaciones móviles hoy o el cumplimiento corporativo con Microsoft Purview son imprescindibles en tu día a día.',
					'Elige Noura si prefieres escritura estructurada en archivos Markdown simples en disco, buscas cifrado de extremo a extremo completo con autoalojamiento MIT opcional, necesitas una app nativa para Linux, macOS y Windows sin bloqueos de OneDrive ni actualizaciones forzadas de Copilot, quieres dictado y transcripción de reuniones sin conexión o necesitas agentes Orbs persistentes trabajando de forma segura sobre tu carpeta.',
					'Para probar Noura con notas de OneNote, exporta una sección o páginas clave como Word (.docx) o HTML, conviértelas a Markdown (con Pandoc o un exportador abierto de OneNote a Markdown), abre esa carpeta directo en Noura y activa Calendario, Tareas, Proyectos, Transcripción o IA en Ajustes > Complementos.',
				],
			},
		],
		takeaways: [
			'OneNote lidera en escritura con lápiz óptico, lienzos libres e integración con Microsoft 365 y Purview, pero encierra las libretas en archivos .one propietarios sobre OneDrive, sin Markdown nativo, sin E2EE completo por defecto y sin app de escritorio para Linux.',
			'Noura es código abierto MIT en macOS, Windows y Linux con archivos Markdown locales ilimitados, sincronización E2EE de conocimiento cero desde $0 (o autoalojamiento gratuito), transcripción sin conexión y plugins WebAssembly aislados.',
			'En lugar de Copilot Notebooks atados a un paquete de Microsoft 365 o máquinas virtuales en la nube, los Orbs de Noura ejecutan rutinas programadas y por eventos directo sobre tu carpeta Markdown bajo Grants firmados y comprobaciones de la Regla de Dos.',
		],
		relatedLinks: [
			{
				label: 'Noura vs. Notion',
				href: '/es/blog/noura-vs-notion/',
			},
			{
				label: 'Noura vs. Obsidian',
				href: '/es/blog/noura-vs-obsidian/',
			},
			{
				label: 'Noura vs. Craft',
				href: '/es/blog/noura-vs-craft/',
			},
			{
				label: 'Mejores alternativas a Notion',
				href: '/es/blog/best-notion-alternatives/',
			},
		],
		faqs: [
			{
				question:
					'¿Admite OneNote importación o exportación nativa de Markdown?',
				answer:
					'No. OneNote guarda las libretas en su formato propietario .one en OneDrive y solo exporta a PDF, Word (.docx) o archivos .onepkg exclusivos de Windows. Llevar páginas de OneNote a Noura requiere exportar a .docx o HTML y convertir a archivos .md antes de abrir la carpeta en Noura.',
			},
			{
				question:
					'¿Cuenta OneNote con cifrado de extremo a extremo por defecto?',
				answer:
					'No. OneNote cifra los datos en tránsito y en los servidores de Microsoft, donde Microsoft gestiona las claves, y solo permite proteger manualmente secciones individuales con contraseña. Noura cifra todos los bytes sincronizados en tu dispositivo antes de subirlos tanto en planes alojados como en su servidor autoalojado MIT.',
			},
			{
				question:
					'¿Qué pasó con OneNote para Windows 10 y los componentes Loop?',
				answer:
					'Microsoft finalizó el soporte de la antigua aplicación OneNote para Windows 10 (UWP) el 14 de octubre de 2025, unificando a los usuarios de Windows en el cliente de escritorio de OneNote. Además, retiró los componentes Loop dentro de OneNote para la web en septiembre de 2026.',
			},
			{
				question:
					'¿Cómo se comparan los precios de Microsoft 365 en 2026 con Noura?',
				answer:
					'OneNote es gratuito con una cuota compartida de 5 GB en OneDrive. Ampliar a 1 TB con Copilot cuesta $9.99/mes o $99.99/año en Microsoft 365 Personal (el plan Classic de $69.99/año sin Copilot requiere bajar de plan manualmente) y $12.99/mes o $129.99/año en Family, con subidas comerciales de M365 desde el 1 de julio de 2026. La app de escritorio MIT de Noura es gratuita e ilimitada sin conexión, la sincronización E2EE alojada cuesta $0 Gratis (100 MB), $4/mes anual Standard u $8/mes anual Plus, y autoalojar cuesta $0.',
			},
			{
				question:
					'¿Tiene OneNote una aplicación nativa de escritorio para Linux?',
				answer:
					'No. En Linux, OneNote solo está disponible desde el navegador o como PWA. Noura ofrece hoy una aplicación de escritorio nativa en Rust para Linux junto con macOS y Windows, y las apps para iOS y Android están previstas en la hoja de ruta.',
			},
		],
	},
};
