import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'rewriting-from-typescript-and-tauri-to-rust-and-egui',
		title: 'Rewriting our TypeScript and Tauri app in pure Rust and egui',
		metaTitle: 'Rewriting from Tauri and TypeScript to Rust and egui | Noura',
		description:
			'Why Noura left Tauri and TypeScript for pure Rust, egui, eframe, and wgpu: the crate split, real gains, and the desktop work browsers used to hide.',
		category: 'Engineering',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: 'December 19, 2026',
		readingTime: '7 min read',
		author: 'Noura Team',
		lead: 'Noura started as a TypeScript desktop interface running inside Tauri over a Rust backend. On November 14, 2026, after signing off on feature parity, we merged PR #16 and deleted the legacy TypeScript and Tauri app. Moving the interface to pure Rust with egui, eframe, and wgpu removed the embedded WebView and IPC layer, and it also handed us desktop plumbing that browsers normally hide.',
		heroVisual: {
			src: '/blog/rewriting-from-typescript-and-tauri-to-rust-and-egui.webp',
			alt: 'Transition from the previous TypeScript and WebView stack to a native Rust and egui desktop binary',
			caption:
				'The rewritten desktop app runs directly on eframe and wgpu with no embedded browser process between your keyboard and your Markdown files.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-we-left-tauri-and-webview',
				heading: 'Why we moved off TypeScript and Tauri',
				paragraphs: [
					'Tauri works well when you want web layout tools backed by Rust. Unlike Electron, it reuses the operating system WebView instead of bundling a separate copy of Chromium. Still, the legacy Noura app carried two runtimes, two build toolchains, and a thick bridge between them.',
					'Every user action crossed a serialized IPC boundary. Inside src-tauri/src/commands/, separate adapter files handled ai, chats, files, objects, os_integration, plugins, raw_markdown, and workspace calls, alongside a large sync_commands.rs bridge. On the frontend, apps/app duplicated domain shapes in TypeScript and waited on async command round trips to render file trees, editors, and plugin screens.',
					'Once the workspace format, sync protocol, MCP server, and WebAssembly plugin host were already maturing in Rust, keeping a web runtime strictly to draw pixels became the odd layer out. PR #16 finished the transition on November 14, 2026 and removed apps/app and src-tauri/ once parity checks passed.',
				],
				diagram: {
					src: '/blog/diagrams/rust-stack-comparison-en.webp',
					alt: 'Layered architecture diagram comparing the legacy TypeScript and Tauri WebView stack with JSON IPC against Noura’s pure Rust stack using app-core, app-ui, and editor-egui',
					caption: 'Dropping Tauri and the OS WebView removed the JSON IPC bridge between the UI and Rust core. All desktop screens now call typed Rust state directly.',
					width: 1840,
					height: 860,
				},
			},
			{
				id: 'how-the-rust-crates-fit-together',
				heading: 'Separating product logic from pixels',
				paragraphs: [
					'The rewrite gave us a chance to draw strict crate boundaries instead of folding UI state into desktop glue. Each layer lives inside one Cargo workspace and builds with the same toolchain.',
					'workspace-format owns parsing, validation, and canonical serialization of workspace files with no filesystem, database, or credential dependencies. local-core owns safe path resolution, atomic writes, SQLite full-text indexing, file watching, reconciliation, and OS credentials.',
					'Above storage, app-core holds product behavior and view state with zero UI dependency, so future mobile clients can reuse the same state transitions without rewriting business rules. editor-core holds the Markdown buffer, parsing, and reveal rules with zero UI dependency as well. On the rendering side, editor-egui pairs editor-core with glyphon, unicode-linebreak, and unicode-segmentation to draw text through wgpu, while app-ui draws screens and the plugin widget kit by calling only app-core. apps/desktop stays a thin shell for windows, native menus, drag and drop, notifications, and updates.',
				],
			},
			{
				id: 'what-got-better',
				heading: 'What improved after dropping the WebView',
				paragraphs: [
					'Removing the embedded WebView and JavaScript heap lowered startup latency and memory overhead, especially when opening large workspaces or switching between notes, search, and plugins. There is no browser engine warming up before the first frame draws.',
					'The bigger day-to-day gain for engineering was removing the cross-language boundary. Adding a feature no longer means editing a Rust service, adding a Tauri command adapter, regenerating or mirroring TypeScript types, and writing mock IPC handlers for tests. Desktop UI, plugin host, mcp-server, and sync-server all compile against the same typed Rust contracts. The only TypeScript remaining in the product repository sits in sdk/typescript for plugin authors, because jco requires Node and npm.',
					'Headless UI testing replaced browser harnesses. With AccessKit enabled in eframe and egui_kittest in cargo test, UI tests drive real screens headlessly, locate buttons and inputs by role and label, simulate clicks and keystrokes, and verify app behavior without spinning up a browser process or headless WebDriver. Separate wgpu rendering tests draw screens to PNG files directly from the same Rust binary.',
				],
				table: {
					headers: ['Engineering area', 'Tauri + WebView', 'Rust + egui'],
					rows: [
						[
							'Runtime overhead',
							'OS WebView process plus JavaScript heap alongside Rust backend',
							'Single native binary rendering through eframe and wgpu',
						],
						[
							'UI-to-core boundary',
							'Async serialized IPC commands across src-tauri/src/commands/',
							'Direct typed Rust calls from app-ui into app-core',
						],
						[
							'Shared types and toolchain',
							'Rust backend paired with TypeScript frontend builds and type mirrors',
							'One Cargo workspace shared by desktop, MCP, sync, and core',
						],
						[
							'Automated UI testing',
							'Browser-based harnesses or mocked IPC layers',
							'Headless AccessKit tests with egui_kittest in cargo test',
						],
						[
							'Markdown rendering',
							'DOM layout and browser text selection rules',
							'editor-core buffer with glyphon and wgpu via editor-egui',
						],
						[
							'OS integration',
							'Tauri plugin wrappers and web API fallbacks',
							'Direct crates: muda, drag, ashpd, AppKit, and Win32 hooks',
						],
						[
							'Accessibility',
							'HTML semantics handled by the browser engine',
							'Explicit AccessKit roles, labels, and state on custom widgets',
						],
						[
							'Mobile reuse path',
							'Shared Rust core behind a web frontend wrapper',
							'UI-free app-core and editor-core ready for native mobile UIs',
						],
					],
				},
			},
			{
				id: 'what-browsers-used-to-give-us-for-free',
				heading: 'What was harder without a browser',
				paragraphs: [
					'Dropping a WebView also means giving up decades of browser work. Everything HTML and CSS handle out of the box had to be built or wired up in Rust:',
				],
				bullets: [
					'Text editing and font fallback: building a custom Markdown editor in immediate mode meant handling shaping, Unicode line breaking, grapheme segmentation, selection, and reveal rules ourselves in editor-core and editor-egui, while keeping unchanged notes byte-for-byte identical through open, display, and close. Even symbols like Command and Shift in the command palette needed system font fallback because egui’s bundled fonts omit them.',
					'Native menus and Linux window controls: macOS and Windows native menu bars run through muda, while Linux disables muda’s GTK backend and renders frameless window buttons directly. apps/desktop reads GNOME’s button-layout preference over the XDG Settings portal via ashpd (falling back to gsettings and listening for live changes) so close, minimize, and maximize buttons land on the side the desktop expects.',
					'Drag and drop across OS windows: dragging a tree row out of a window goes through the drag crate, and dragging files in from Finder or Explorer required AppKit and Win32 pointer queries because winit does not report the live cursor position during external file drags.',
					'Embedded PDF rendering: without a browser PDF viewer, tabs and embedded PDFs rely on hayro in pure Rust for parsing, unlocking, and tile rendering. Even debug builds needed explicit Cargo profile optimization overrides for hayro and its decoders so pages stayed usable during development.',
					'Accessibility parity: HTML gives you headings, buttons, focus order, and form roles automatically. In egui, every custom control, list row, and plugin widget has to expose accurate AccessKit roles, names, and state so screen readers and egui_kittest tests see a coherent tree.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura desktop app rendering the Calendar view natively through egui and wgpu without a WebView',
					caption:
						'Custom desktop grids, sidebars, and plugin views render through app-ui and wgpu with AccessKit labels wired explicitly for screen readers and headless tests.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'when-this-trade-off-makes-sense',
				heading: 'When dropping the WebView pays off',
				paragraphs: [
					'Rewriting a working Tauri interface in egui is rarely worth the effort for a typical SaaS dashboard or a document viewer where web typography, CSS grids, and off-the-shelf component ecosystems save months. You inherit real platform maintenance on macOS, Windows, and Linux the day you step off the WebView.',
					'For Noura, the trade-off lined up with the rest of the architecture. The canonical workspace format, safe file engine, Markdown byte-identity guarantees, collaboration sandbox, MCP server, and WebAssembly plugin host were already written in Rust. Unifying the desktop UI onto the same workspace removed a whole layer of serialization glue, made headless AccessKit UI testing part of cargo test, and kept future mobile clients clean behind app-core.',
					'You can download the native Rust build for macOS, Windows, or Linux at noura.app, or browse the MIT source under apps/desktop, crates/app-ui, crates/app-core, and crates/editor-egui to see how every piece fits together.',
				],
			},
		],
		takeaways: [
			'PR #16 removed the legacy TypeScript and Tauri app on November 14, 2026 after parity sign-off, unifying desktop UI, core storage, MCP, sync, and plugin host in one Rust workspace.',
			'UI-free crates (app-core and editor-core) keep product state and Markdown editing independent from egui, eframe, and wgpu, leaving a direct path for future mobile clients.',
			'Dropping the WebView removed IPC boilerplate and enabled headless AccessKit tests with egui_kittest, at the real cost of wiring text shaping, menus, Linux window buttons, drag and drop, PDFs (hayro), and accessibility ourselves.',
		],
		relatedLinks: [
			{ label: 'Explore Notes', href: '/product/notes/' },
			{ label: 'Noura for Linux', href: '/solutions/linux/' },
			{ label: 'Developers guide', href: '/solutions/developers/' },
		],
		faqs: [
			{
				question: 'Why did Noura switch away from Tauri when Tauri already avoids bundling Chromium?',
				answer:
					'Tauri avoids shipping Chromium, yet it still runs an OS WebView process, a JavaScript runtime, a separate frontend build, and a serialized IPC layer between TypeScript and Rust. Moving to pure Rust removed that cross-language bridge and aligned the desktop UI with the rest of the Cargo workspace.',
			},
			{
				question: 'Is there any TypeScript left in the Noura repository?',
				answer:
					'Yes, only in sdk/typescript, which provides the @noura packages, types, mock host, and CLI for TypeScript plugin authors because jco requires Node and npm. The desktop app, editor, core, sync server, and MCP server are all Rust.',
			},
			{
				question: 'How does Noura test its desktop UI without a browser?',
				answer:
					'Noura uses egui_kittest together with AccessKit inside cargo test to drive real screens headlessly, query controls by label and role, and simulate interactions. Separate wgpu tests also render screens to PNG files directly from Rust.',
			},
			{
				question: 'What happens to mobile apps without a shared web frontend?',
				answer:
					'Because app-core and editor-core carry zero UI dependencies, future mobile clients can reuse Noura’s product behavior, storage contracts, and Markdown editor logic directly behind native mobile UI layers instead of wrapping a desktop WebView.',
			},
		],
	},
	fr: {
		slug: 'rewriting-from-typescript-and-tauri-to-rust-and-egui',
		title: 'Réécrire notre application TypeScript et Tauri en Rust et egui',
		metaTitle: 'Réécrire Noura de Tauri et TypeScript vers Rust et egui',
		description:
			'Pourquoi Noura a quitté Tauri et TypeScript pour Rust, egui, eframe et wgpu : découpage des crates, gains réels et travail desktop que le web cachait.',
		category: 'Ingénierie',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 décembre 2026',
		readingTime: '7 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Noura a commencé comme une interface TypeScript hébergée dans Tauri au-dessus d’un moteur Rust. Le 14 novembre 2026, après validation de la parité fonctionnelle, nous avons fusionné la PR #16 et supprimé l’ancienne application TypeScript et Tauri. Passer à du Rust pur avec egui, eframe et wgpu a éliminé la WebView et la couche IPC, tout en nous confiant la plomberie desktop que les navigateurs masquent d’ordinaire.',
		heroVisual: {
			src: '/blog/rewriting-from-typescript-and-tauri-to-rust-and-egui.webp',
			alt: 'Passage de l’ancienne pile TypeScript et WebView vers un binaire natif Rust et egui',
			caption:
				'La nouvelle application de bureau tourne directement sur eframe et wgpu, sans processus navigateur intercalé entre votre clavier et vos fichiers Markdown.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-we-left-tauri-and-webview',
				heading: 'Pourquoi nous avons quitté TypeScript et Tauri',
				paragraphs: [
					'Tauri rend bien service lorsqu’on veut bâtir une interface avec les outils du web au-dessus de Rust. Contrairement à Electron, il réutilise la WebView du système au lieu d’embarquer Chromium. L’ancienne version de Noura cumulait malgré tout deux environnements d’exécution, deux chaînes de compilation et une épaisse passerelle entre les deux.',
					'Chaque geste utilisateur traversait une frontière IPC sérialisée. Sous src-tauri/src/commands/, des fichiers d’adaptation distincts géraient ai, chats, files, objects, os_integration, plugins, raw_markdown et workspace, accompagnés d’un imposant module sync_commands.rs. Côté frontend, apps/app dupliquait les types du domaine en TypeScript et attendait des allers-retours asynchrones pour afficher les arbres de fichiers, les éditeurs et les écrans d’extension.',
					'Une fois le format d’espace, le protocole de synchronisation, le serveur MCP et l’hôte d’extensions WebAssembly bien engagés en Rust, conserver une WebView uniquement pour dessiner des pixels devenait la pièce isolée de l’ensemble. La PR #16 a conclu la transition le 14 novembre 2026 en supprimant apps/app et src-tauri/.',
				],
				diagram: {
					src: '/blog/diagrams/rust-stack-comparison-fr.webp',
					alt: 'Schéma comparant l’ancienne pile TypeScript et Tauri avec passerelle JSON IPC et la nouvelle pile Rust unifiée composée de app-core, app-ui et editor-egui',
					caption: 'Quitter Tauri et la WebView a supprimé la passerelle JSON IPC entre l’interface et le noyau Rust. Chaque écran lit désormais des états typés directement.',
					width: 1840,
					height: 860,
				},
			},
			{
				id: 'how-the-rust-crates-fit-together',
				heading: 'Séparer la logique produit de l’affichage',
				paragraphs: [
					'La réécriture nous a permis de tracer des frontières strictes entre les crates plutôt que de mêler l’état de l’interface au code système. Chaque couche vit dans un seul espace Cargo et compile avec la même chaîne d’outils.',
					'workspace-format assure l’analyse, la validation et la sérialisation canonique des fichiers sans dépendance au disque, aux bases de données ni aux identifiants. local-core prend en charge la résolution sûre des chemins, les écritures atomiques, l’indexation plein texte SQLite, la surveillance de fichiers, la réconciliation et le trousseau du système.',
					'Au-dessus du stockage, app-core réunit le comportement produit et l’état des vues sans aucune dépendance graphique, afin que de futurs clients mobiles réutilisent les mêmes transitions sans réécrire les règles métier. editor-core gère le tampon Markdown, l’analyse syntaxique et les règles d’affichage sans dépendance d’interface lui non plus. Pour le rendu, editor-egui associe editor-core à glyphon, unicode-linebreak et unicode-segmentation sur wgpu, tandis que app-ui dessine les écrans et la trousse de composants en appelant uniquement app-core. apps/desktop demeure une coquille fine consacrée aux fenêtres, aux menus natifs, au glisser-déposer, aux notifications et aux mises à jour.',
				],
			},
			{
				id: 'what-got-better',
				heading: 'Ce qui s’est amélioré sans WebView',
				paragraphs: [
					'Retirer la WebView embarquée et le tas mémoire JavaScript a réduit la latence de démarrage et l’empreinte mémoire, notamment à l’ouverture de grands dossiers ou lors des bascules entre notes, recherche et extensions. Aucun moteur de navigateur ne s’initialise avant la première image.',
					'Au quotidien, le gain le plus tangible pour l’équipe a été la disparition de la frontière inter-langages. Ajouter une fonction ne demande plus de modifier un service Rust, d’écrire un adaptateur de commande Tauri, de recopier les types en TypeScript et de simuler l’IPC dans les tests. L’interface desktop, l’hôte d’extensions, mcp-server et sync-server compilent tous sur les mêmes contrats Rust typés. Le seul code TypeScript restant dans le dépôt produit se trouve dans sdk/typescript pour les auteurs d’extensions, car jco requiert Node et npm.',
					'Les tests ont gagné en fiabilité. Avec AccessKit activé dans eframe et egui_kittest dans cargo test, les tests d’interface pilotent de vrais écrans sans fenêtre visible, repèrent boutons et champs par rôle et libellé, simulent clics et frappes clavier, et vérifient le comportement sans lancer de navigateur ni WebDriver. Des tests wgpu dédiés produisent aussi des rendus PNG directement depuis Rust.',
				],
				table: {
					headers: ['Domaine technique', 'Tauri + WebView', 'Rust + egui'],
					rows: [
						[
							'Charge d’exécution',
							'Processus WebView système et tas JavaScript en plus du moteur Rust',
							'Binaire natif unique rendu via eframe et wgpu',
						],
						[
							'Frontière interface / noyau',
							'Commandes IPC asynchrones sérialisées dans src-tauri/src/commands/',
							'Appels Rust typés directs de app-ui vers app-core',
						],
						[
							'Types partagés et outillage',
							'Backend Rust couplé à un build frontend TypeScript et des types miroirs',
							'Un seul espace Cargo commun au bureau, à MCP, à la synchro et au noyau',
						],
						[
							'Tests d’interface',
							'Harnais navigateur ou simulations d’appels IPC',
							'Tests AccessKit sans tête via egui_kittest dans cargo test',
						],
						[
							'Rendu Markdown',
							'Mise en page DOM et sélection de texte du navigateur',
							'Tampon editor-core peint avec glyphon et wgpu via editor-egui',
						],
						[
							'Intégration système',
							'Enveloppes de modules Tauri et solutions de repli web',
							'Crates directes : muda, drag, ashpd, AppKit et crochets Win32',
						],
						[
							'Accessibilité',
							'Sémantique HTML prise en charge par le navigateur',
							'Rôles, libellés et états AccessKit explicites sur chaque composant',
						],
						[
							'Portabilité mobile',
							'Noyau Rust partagé derrière une enveloppe web',
							'app-core et editor-core sans UI prêts pour des interfaces natives',
						],
					],
				},
			},
			{
				id: 'what-browsers-used-to-give-us-for-free',
				heading: 'Ce qui a été plus difficile sans navigateur',
				paragraphs: [
					'Quitter une WebView, c’est aussi renoncer à des décennies de travail déjà fait par les navigateurs. Tout ce que HTML et CSS gèrent par défaut a dû être écrit ou branché en Rust :',
				],
				bullets: [
					'Édition de texte et polices de secours : concevoir un éditeur Markdown sur mesure en mode immédiat a exigé de gérer la mise en forme, la césure Unicode, la segmentation de graphèmes, la sélection et le masquage de syntaxe dans editor-core et editor-egui, tout en laissant toute note inchangée identique octet pour octet entre l’ouverture et la fermeture. Même des symboles comme Commande et Maj dans la palette ont nécessité un repli vers les polices système, car celles livrées avec egui ne les contiennent pas.',
					'Menus natifs et boutons de fenêtre Linux : les barres de menus macOS et Windows passent par muda, tandis que Linux désactive le moteur GTK de muda et dessine les contrôles de fenêtre sans bordure. apps/desktop lit le réglage button-layout de GNOME via le portail XDG Settings (avec ashpd, un repli sur gsettings et une écoute des changements) afin de placer fermer, réduire et agrandir du côté attendu.',
					'Glisser-déposer entre fenêtres : faire glisser une ligne de l’arborescence hors de la fenêtre passe par la crate drag, tandis que recevoir des fichiers depuis le Finder ou l’Explorateur a demandé des requêtes AppKit et Win32 pour suivre le curseur, winit ne le transmettant pas pendant un glisser externe.',
					'Affichage PDF intégré : sans lecteur PDF de navigateur, les onglets et PDF intégrés s’appuient sur hayro en Rust pur pour l’analyse, le déverrouillage et le rendu par tuiles. Les compilations de débogage ont même exigé des options d’optimisation Cargo dédiées pour hayro et ses décodeurs afin que le rendu reste exploitable.',
					'Parité d’accessibilité : le HTML fournit automatiquement titres, boutons, ordre de tabulation et rôles de formulaire. Dans egui, chaque contrôle personnalisé, ligne de liste et composant d’extension doit exposer des rôles, noms et états AccessKit justes pour les lecteurs d’écran et les tests egui_kittest.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'L’application Noura rendant la vue Calendrier nativement via egui et wgpu sans WebView',
					caption:
						'Les grilles, panneaux latéraux et vues d’extension s’affichent via app-ui et wgpu avec des libellés AccessKit déclarés explicitement pour les lecteurs d’écran et les tests sans tête.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'when-this-trade-off-makes-sense',
				heading: 'Quand abandonner la WebView vaut la peine',
				paragraphs: [
					'Réécrire une interface Tauri fonctionnelle en egui vaut rarement le coût pour un tableau de bord SaaS ou une application de formulaires où la typographie web, les grilles CSS et les bibliothèques prêtes à l’emploi font gagner des mois. Quitter la WebView impose une vraie maintenance plateforme sur macOS, Windows et Linux.',
					'Dans le cas de Noura, l’équation s’accordait avec le reste de l’architecture. Le format de l’espace, le moteur de fichiers sûr, la fidélité octet pour octet du Markdown, le bac à sable collaboratif, le serveur MCP et l’hôte d’extensions WebAssembly vivaient déjà en Rust. Ramener l’interface dans le même espace Cargo a supprimé toute une couche de sérialisation, intégré les tests d’interface AccessKit dans cargo test et préparé proprement les futurs clients mobiles autour de app-core.',
					'Vous pouvez télécharger la version Rust native pour macOS, Windows ou Linux sur noura.app, ou consulter le code MIT dans apps/desktop, crates/app-ui, crates/app-core et crates/editor-egui.',
				],
			},
		],
		takeaways: [
			'La PR #16 a supprimé l’ancienne application TypeScript et Tauri le 14 novembre 2026 après validation de la parité, réunissant l’interface, le stockage, MCP, la synchro et les extensions dans un seul espace Rust.',
			'Les crates sans interface (app-core et editor-core) gardent l’état produit et l’éditeur Markdown indépendants de egui, eframe et wgpu, ouvrant une voie directe aux futurs clients mobiles.',
			'Retirer la WebView a supprimé la plomberie IPC et permis des tests AccessKit sans tête via egui_kittest, au prix d’un travail explicite sur le texte, les menus, les boutons Linux, le glisser-déposer, les PDF (hayro) et l’accessibilité.',
		],
		relatedLinks: [
			{ label: 'Découvrir Notes', href: '/fr/product/notes/' },
			{ label: 'Noura pour Linux', href: '/fr/solutions/linux/' },
			{ label: 'Guide développeurs', href: '/fr/solutions/developers/' },
		],
		faqs: [
			{
				question:
					'Pourquoi Noura a-t-il quitté Tauri alors que Tauri n’embarque déjà pas Chromium ?',
				answer:
					'Tauri évite de distribuer Chromium, mais conserve un processus WebView système, un moteur JavaScript, un build frontend séparé et une couche IPC sérialisée entre TypeScript et Rust. Passer au Rust pur a retiré cette passerelle et aligné l’interface avec tout le reste de l’espace Cargo.',
			},
			{
				question: 'Reste-t-il du TypeScript dans le dépôt de Noura ?',
				answer:
					'Oui, uniquement dans sdk/typescript, qui fournit les paquets @noura, les types, l’hôte simulé et le CLI pour les auteurs d’extensions TypeScript, car jco nécessite Node et npm. L’application de bureau, l’éditeur, le noyau, le serveur de synchronisation et le serveur MCP sont tous écrits en Rust.',
			},
			{
				question: 'Comment Noura teste-t-il son interface de bureau sans navigateur ?',
				answer:
					'Noura combine egui_kittest et AccessKit dans cargo test pour piloter les vrais écrans sans tête, interroger les contrôles par rôle et libellé et simuler les interactions. Des tests wgpu dédiés génèrent aussi des captures PNG directement depuis Rust.',
			},
			{
				question: 'Qu’en est-il des applications mobiles sans frontend web partagé ?',
				answer:
					'Comme app-core et editor-core ne dépendent d’aucune bibliothèque graphique, les futurs clients mobiles pourront réutiliser directement le comportement produit, les contrats de stockage et la logique d’édition Markdown derrière des interfaces mobiles natives.',
			},
		],
	},
	es: {
		slug: 'rewriting-from-typescript-and-tauri-to-rust-and-egui',
		title: 'Reescribir nuestra app de TypeScript y Tauri en Rust puro y egui',
		metaTitle: 'Reescribir de Tauri y TypeScript a Rust y egui | Noura',
		description:
			'Por qué Noura dejó Tauri y TypeScript por Rust puro, egui, eframe y wgpu: separación en crates, mejoras reales y el trabajo de escritorio que el navegador ocultaba.',
		category: 'Ingeniería',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 de diciembre de 2026',
		readingTime: '7 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Noura empezó como una interfaz de escritorio en TypeScript dentro de Tauri sobre un backend en Rust. El 14 de noviembre de 2026, tras aprobar la paridad de funciones, integramos el PR #16 y eliminamos la app anterior de TypeScript y Tauri. Pasar la interfaz a Rust puro con egui, eframe y wgpu eliminó el WebView embebido y la capa IPC, y también nos puso al frente de toda la plomería de escritorio que los navegadores suelen ocultar.',
		heroVisual: {
			src: '/blog/rewriting-from-typescript-and-tauri-to-rust-and-egui.webp',
			alt: 'Transición de la pila anterior de TypeScript y WebView a un binario nativo de escritorio en Rust y egui',
			caption:
				'La aplicación de escritorio reescrita corre directamente sobre eframe y wgpu sin ningún proceso de navegador embebido entre tu teclado y tus archivos Markdown.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'why-we-left-tauri-and-webview',
				heading: 'Por qué dejamos TypeScript y Tauri',
				paragraphs: [
					'Tauri funciona bien cuando quieres maquetar con herramientas web respaldadas por Rust. A diferencia de Electron, reutiliza el WebView del sistema operativo en lugar de incluir una copia aparte de Chromium. Aun así, la app anterior de Noura cargaba con dos entornos de ejecución, dos cadenas de compilación y un puente grueso entre ambos.',
					'Cada acción del usuario cruzaba una frontera IPC serializada. Dentro de src-tauri/src/commands/, distintos archivos adaptadores manejaban llamadas de ai, chats, files, objects, os_integration, plugins, raw_markdown y workspace, junto con un gran puente sync_commands.rs. En el frontend, apps/app duplicaba los tipos del dominio en TypeScript y esperaba ida y vuelta asíncrona para dibujar árboles de archivos, editores y pantallas de plugins.',
					'Cuando el formato de espacio de trabajo, el protocolo de sincronización, el servidor MCP y el host de plugins WebAssembly ya maduraban en Rust, mantener un entorno web solo para pintar píxeles se convirtió en la pieza disonante. El PR #16 cerró la transición el 14 de noviembre de 2026 y eliminó apps/app y src-tauri/ tras validar la paridad.',
				],
				diagram: {
					src: '/blog/diagrams/rust-stack-comparison-es.webp',
					alt: 'Diagrama de arquitectura por capas comparando la pila anterior de TypeScript y Tauri WebView con JSON IPC frente a la pila en Rust puro de Noura con app-core, app-ui y editor-egui',
					caption: 'Dejar Tauri y el WebView del sistema eliminó el puente JSON IPC entre la interfaz y el núcleo en Rust. Todas las pantallas de escritorio llaman ahora directamente al estado tipado en Rust.',
					width: 1840,
					height: 860,
				},
			},
			{
				id: 'how-the-rust-crates-fit-together',
				heading: 'Separar la lógica del producto de los píxeles',
				paragraphs: [
					'La reescritura nos dio la oportunidad de trazar límites estrictos entre crates en lugar de mezclar el estado de la interfaz con código del sistema. Cada capa vive dentro de un solo workspace de Cargo y se compila con la misma cadena de herramientas.',
					'workspace-format se encarga de analizar, validar y serializar de forma canónica los archivos del espacio sin depender del sistema de archivos, bases de datos ni credenciales. local-core maneja la resolución segura de rutas, escrituras atómicas, indexación de texto completo en SQLite, observación de archivos, reconciliación y credenciales del sistema operativo.',
					'Por encima del almacenamiento, app-core concentra el comportamiento del producto y el estado de las vistas sin depender de ninguna interfaz gráfica, para que futuros clientes móviles reutilicen las mismas transiciones sin reescribir reglas de negocio. editor-core gestiona el búfer Markdown, el análisis y las reglas de revelado también sin dependencia gráfica. En el renderizado, editor-egui combina editor-core con glyphon, unicode-linebreak y unicode-segmentation para dibujar texto sobre wgpu, mientras que app-ui dibuja pantallas y el kit de controles para plugins llamando únicamente a app-core. apps/desktop queda como una capa delgada para ventanas, menús nativos, arrastrar y soltar, notificaciones y actualizaciones.',
				],
			},
			{
				id: 'what-got-better',
				heading: 'Qué mejoró al quitar el WebView',
				paragraphs: [
					'Eliminar el WebView embebido y el montículo de memoria de JavaScript redujo la latencia de arranque y el consumo de memoria, sobre todo al abrir espacios grandes o alternar entre notas, búsqueda y plugins. No hay ningún motor de navegador calentándose antes de dibujar el primer cuadro.',
					'La mayor ganancia diaria en ingeniería fue eliminar la frontera entre lenguajes. Agregar una función ya no exige editar un servicio en Rust, añadir un adaptador de comando Tauri, regenerar o replicar tipos en TypeScript y escribir simuladores de IPC para pruebas. La interfaz de escritorio, el host de plugins, mcp-server y sync-server compilan contra exactamente los mismos contratos tipados en Rust. El único TypeScript que queda en el repositorio del producto vive en sdk/typescript para autores de plugins, porque jco requiere Node y npm.',
					'Las pruebas de interfaz sin cabeza reemplazaron a los bancos basados en navegador. Con AccessKit activado en eframe y egui_kittest en cargo test, las pruebas manejan pantallas reales sin abrir ventana, ubican botones y campos por rol y etiqueta, simulan clics y pulsaciones de teclas y validan el comportamiento sin levantar un proceso de navegador ni WebDriver. Pruebas separadas de wgpu también renderizan pantallas a archivos PNG directamente desde el mismo binario en Rust.',
				],
				table: {
					headers: ['Área de ingeniería', 'Tauri + WebView', 'Rust + egui'],
					rows: [
						[
							'Carga en ejecución',
							'Proceso WebView del sistema y memoria JavaScript junto al backend Rust',
							'Un solo binario nativo renderizado con eframe y wgpu',
						],
						[
							'Frontera interfaz / núcleo',
							'Comandos IPC asíncronos serializados en src-tauri/src/commands/',
							'Llamadas tipadas directas en Rust de app-ui hacia app-core',
						],
						[
							'Tipos compartidos y herramientas',
							'Backend Rust acoplado a compilaciones TypeScript y tipos duplicados',
							'Un solo workspace Cargo compartido por escritorio, MCP, sincronización y núcleo',
						],
						[
							'Pruebas automatizadas de UI',
							'Entornos basados en navegador o capas IPC simuladas',
							'Pruebas AccessKit sin cabeza con egui_kittest en cargo test',
						],
						[
							'Renderizado Markdown',
							'Maquetación DOM y selección de texto del navegador',
							'Búfer editor-core con glyphon y wgpu mediante editor-egui',
						],
						[
							'Integración con el SO',
							'Envoltorios de plugins Tauri y alternativas web',
							'Crates directas: muda, drag, ashpd, AppKit y ganchos Win32',
						],
						[
							'Accesibilidad',
							'Semántica HTML gestionada por el motor del navegador',
							'Roles, etiquetas y estados AccessKit explícitos en controles propios',
						],
						[
							'Reutilización en móvil',
							'Núcleo Rust compartido detrás de un envoltorio web',
							'app-core y editor-core sin UI listos para interfaces móviles nativas',
						],
					],
				},
			},
			{
				id: 'what-browsers-used-to-give-us-for-free',
				heading: 'Qué resultó más difícil sin navegador',
				paragraphs: [
					'Soltar un WebView también significa renunciar a décadas de trabajo resuelto por los navegadores. Todo lo que HTML y CSS entregan de serie tuvo que construirse o conectarse en Rust:',
				],
				bullets: [
					'Edición de texto y fuentes de respaldo: crear un editor Markdown a medida en modo inmediato implicó encargarnos nosotros mismos del moldeado tipográfico, saltos de línea Unicode, segmentación de grafemas, selección y reglas de revelado en editor-core y editor-egui, manteniendo las notas sin cambios idénticas byte a byte al abrir, mostrar y cerrar. Incluso símbolos como Comando y Mayús en la paleta necesitaron respaldo en fuentes del sistema porque las fuentes incluidas con egui no los traen.',
					'Menús nativos y controles de ventana en Linux: las barras de menús nativas en macOS y Windows usan muda, mientras Linux desactiva el backend GTK de muda y dibuja directamente los botones de ventana sin borde. apps/desktop lee la preferencia button-layout de GNOME mediante el portal XDG Settings con ashpd (con respaldo en gsettings y escucha en vivo) para que cerrar, minimizar y maximizar queden del lado esperado.',
					'Arrastrar y soltar entre ventanas del sistema: arrastrar una fila del árbol fuera de la ventana pasa por la crate drag, mientras que recibir archivos desde Finder o el Explorador exigió consultas de puntero en AppKit y Win32 porque winit no informa la posición en vivo del cursor durante arrastres externos.',
					'Renderizado integrado de PDF: sin el visor PDF de un navegador, las pestañas y PDF incrustados dependen de hayro en Rust puro para analizar, desbloquear y dibujar por mosaicos. Incluso las compilaciones de depuración necesitaron reglas explícitas de optimización en Cargo para hayro y sus decodificadores para que las páginas respondieran bien al desarrollar.',
					'Paridad de accesibilidad: HTML entrega encabezados, botones, orden de foco y roles de formulario automáticamente. En egui, cada control propio, fila de lista y widget de plugin debe exponer roles, nombres y estados AccessKit precisos para que lectores de pantalla y pruebas con egui_kittest vean un árbol coherente.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Aplicación de escritorio de Noura renderizando la vista Calendario de forma nativa con egui y wgpu sin WebView',
					caption:
						'Las cuadrículas, barras laterales y vistas de plugins se renderizan mediante app-ui y wgpu con etiquetas AccessKit conectadas explícitamente para lectores de pantalla y pruebas sin cabeza.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'when-this-trade-off-makes-sense',
				heading: 'Cuándo vale la pena dejar el WebView',
				paragraphs: [
					'Reescribir una interfaz funcional de Tauri en egui rara vez compensa para un panel SaaS típico o un visor de documentos donde la tipografía web, las cuadrículas CSS y los ecosistemas de componentes ahorran meses. El día que dejas el WebView heredas mantenimiento real de plataforma en macOS, Windows y Linux.',
					'En el caso de Noura, el intercambio encajaba con el resto de la arquitectura. El formato canónico del espacio, el motor seguro de archivos, la fidelidad byte a byte de Markdown, el entorno aislado de colaboración, el servidor MCP y el host de plugins WebAssembly ya estaban en Rust. Unificar la interfaz de escritorio en el mismo workspace eliminó toda una capa de serialización, metió las pruebas de UI con AccessKit dentro de cargo test y dejó el camino limpio para futuros clientes móviles sobre app-core.',
					'Puedes descargar la compilación nativa en Rust para macOS, Windows o Linux en noura.app, o revisar el código MIT en apps/desktop, crates/app-ui, crates/app-core y crates/editor-egui para ver cómo encaja cada pieza.',
				],
			},
		],
		takeaways: [
			'El PR #16 eliminó la app anterior de TypeScript y Tauri el 14 de noviembre de 2026 tras validar la paridad, unificando UI de escritorio, almacenamiento, MCP, sincronización y host de plugins en un solo workspace Rust.',
			'Las crates sin UI (app-core y editor-core) mantienen el estado del producto y la edición Markdown independientes de egui, eframe y wgpu, dejando vía libre para futuros clientes móviles.',
			'Quitar el WebView eliminó el código repetitivo de IPC y habilitó pruebas AccessKit sin cabeza con egui_kittest, al costo real de implementar texto, menús, botones en Linux, arrastrar y soltar, PDF (hayro) y accesibilidad por nuestra cuenta.',
		],
		relatedLinks: [
			{ label: 'Explorar Notas', href: '/es/product/notes/' },
			{ label: 'Noura para Linux', href: '/es/solutions/linux/' },
			{ label: 'Guía para desarrolladores', href: '/es/solutions/developers/' },
		],
		faqs: [
			{
				question: '¿Por qué Noura dejó Tauri si Tauri ya evita empaquetar Chromium?',
				answer:
					'Tauri evita distribuir Chromium, pero igualmente corre un proceso WebView del sistema operativo, un motor JavaScript, una compilación de frontend separada y una capa IPC serializada entre TypeScript y Rust. Pasar a Rust puro eliminó ese puente entre lenguajes y alineó la interfaz de escritorio con el resto del workspace de Cargo.',
			},
			{
				question: '¿Queda algo de TypeScript en el repositorio de Noura?',
				answer:
					'Sí, únicamente en sdk/typescript, que provee los paquetes @noura, tipos, host simulado y CLI para autores de plugins en TypeScript porque jco requiere Node y npm. La aplicación de escritorio, el editor, el núcleo, el servidor de sincronización y el servidor MCP están escritos por completo en Rust.',
			},
			{
				question: '¿Cómo prueba Noura su interfaz de escritorio sin un navegador?',
				answer:
					'Noura usa egui_kittest junto con AccessKit dentro de cargo test para operar pantallas reales sin ventana, buscar controles por etiqueta y rol y simular interacciones. Pruebas separadas de wgpu también renderizan pantallas a archivos PNG directamente desde Rust.',
			},
			{
				question: '¿Qué pasa con las aplicaciones móviles sin un frontend web compartido?',
				answer:
					'Como app-core y editor-core no tienen ninguna dependencia gráfica, los futuros clientes móviles pueden reutilizar el comportamiento del producto, los contratos de almacenamiento y la lógica del editor Markdown directamente detrás de interfaces móviles nativas en lugar de envolver un WebView de escritorio.',
			},
		],
	},
};
