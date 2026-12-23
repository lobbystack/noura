import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'why-every-feature-is-a-webassembly-plugin',
		title: 'Why every feature in Noura is a WebAssembly plugin',
		metaTitle: 'Why every feature in Noura is a WebAssembly plugin | Noura',
		description:
			'Noura keeps a small Rust core and ships Tasks, Projects, Calendar, Dictation, Transcription, and AI as sandboxed WebAssembly plugins on one interface.',
		category: 'Architecture',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: 'December 19, 2026',
		readingTime: '6 min read',
		author: 'Noura Team',
		lead: 'Most desktop workspace apps bolt a plugin API onto the side of a monolith. Third-party extensions get narrow hooks while the built-in features keep private access to the database, filesystem, and UI. Noura takes the opposite route: a small Rust core handles files, search, and the Markdown editor, while Tasks, Projects, Calendar, Dictation, Transcription, and AI all compile to WebAssembly components and run on the exact same capability boundary as third-party code.',
		heroVisual: {
			src: '/blog/why-every-feature-is-a-webassembly-plugin.webp',
			alt: 'Plugins card listing Tasks, Calendar, Projects, Orbs, and Transcription as sandboxed WebAssembly modules',
			caption:
				'Tasks compiles to a WebAssembly component under crates/plugins/tasks and renders through the native egui widget kit while writing plain Markdown files.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'a-small-core-and-six-plugins',
				heading: 'A small Rust core and six built-in plugins',
				paragraphs: [
					'The Rust core in Noura is five crates, plus a native speech engine for audio hardware: workspace-format owns schema validation and deterministic Markdown serialization with no filesystem or database dependencies; local-core handles safe path resolution, atomic writes, SQLite full-text indexing, file watching, and OS credentials; app-core coordinates product behavior and view state; editor-core manages the Markdown buffer and reveal rules; and app-ui draws screens and the plugin widget kit.',
					'Everything people usually treat as core app features sits outside that core in crates/plugins/. Today six built-in plugins ship with the desktop app: tasks, projects, calendar, dictation, transcription, and ai. Each one compiles to the wasm32-wasip2 WebAssembly component target against the noura:plugin@0.1.0 WIT interface and runs inside wasmtime 48.0.12.',
					'Third-party authors target the exact same contract. Rust developers build against plugin-sdk, and TypeScript developers use the packages in sdk/typescript with jco to emit a compatible component. There is no second, privileged API reserved for first-party code.',
				],
				diagram: {
					src: '/blog/diagrams/wasm-plugin-manifest-en.webp',
					alt: 'Minimal Tasks plugin.toml capability manifest alongside how plugin-host validates boundary calls, draws native egui views, and stores Markdown objects',
					caption: 'Every built-in and third-party plugin declares capabilities in plugin.toml. plugin-host checks those grants on every call before rendering native widgets or writing files.',
					width: 1840,
					height: 880,
				},
			},
			{
				id: 'same-sandbox-for-everyone',
				heading: 'One capability boundary for built-in and third-party code',
				paragraphs: [
					'Every plugin runs with WASI imports trapped. A component receives no direct filesystem handle and no raw network socket; it can only call the noura:plugin interfaces backed by capabilities declared in plugin.toml and granted on this device. Writing to files goes through the objects interface, which enforces registered type schemas, revision checks, and blocks restricted folders such as .noura, .git, node_modules, and target.',
					'Settings follow the same separation through the config interface, without needing extra capabilities or raw paths. Workspace-scoped plugin settings live in YAML under .noura/settings/ so they sync cleanly alongside your notes, while device-scoped choices live in app data and never leave the computer.',
					'Capability approvals never live inside workspace files. Opening a shared folder that lists a plugin in .noura/workspace.yaml runs none of that plugin’s code on a device where you have not approved it. The only difference for built-in plugins is how they install: because they ship inside the same signed desktop binary as the kernel, Noura installs them at launch with their declared capabilities pre-approved. Even there, revoking a grant in Settings > Plugins sticks across future app updates, and third-party updates that ask for new capabilities or new read-only AI tools always pause for review. A plugin that Noura’s AI builds for you installs under the access level of the chat or Orb that built it. In Auto, a plugin you ask for installs without a question, and the chat then says what it can do. When a schedule or an event starts the Orb, Noura asks first if the plugin wants the network, your AI providers, the microphone, other apps, or commands of plugins other than Tasks and Projects.',
				],
				table: {
					headers: ['Kernel', 'Built-in plugins', 'Third-party plugins'],
					rows: [
						[
							'Native Rust crates compiled into the desktop binary',
							'Six wasm32-wasip2 components shipped under crates/plugins/',
							'wasm32-wasip2 components installed from a folder or GitHub release',
						],
						[
							'Direct OS, GPU, audio, SQLite, and credential store access',
							'Sandboxed in Wasmtime; WASI filesystem and sockets trapped',
							'Sandboxed in Wasmtime; WASI filesystem and sockets trapped',
						],
						[
							'No plugin approval prompt; forms the trusted runtime',
							'Pre-approved at launch inside the signed app; revocations stay revoked',
							'Explicit per-device approval prompt before install and on new grants',
						],
						[
							'Always active for every open workspace',
							'Toggled per folder via enabled_plugins in .noura/workspace.yaml',
							'Toggled per folder via enabled_plugins in .noura/workspace.yaml',
						],
						[
							'Draws pixels directly with eframe and wgpu',
							'Returns validated UI trees drawn by the app-ui widget kit',
							'Returns validated UI trees drawn by the app-ui widget kit',
						],
						[
							'Defines public WIT interfaces and capability checks',
							'Uses noura:plugin@0.1.0 with plugin-sdk',
							'Uses noura:plugin@0.1.0 with plugin-sdk or sdk/typescript',
						],
					],
				},
			},
			{
				id: 'six-limits-that-push-code-into-the-kernel',
				heading: 'The six limits that move code into the kernel',
				paragraphs: [
					'Building a real workspace under a sandbox forces an explicit rule for what belongs in Rust kernel crates versus WebAssembly. In Noura, every new feature starts as a plugin on the existing interfaces. If it needs a host service that exists without an interface, we add a capability-gated call to plugin.wit (the events interface was added this way so Transcription can trigger Orbs). If the sandbox itself cannot provide something, we build a UI-free kernel engine behind a capability that third-party plugins can use too.',
					'Only six concrete limits push code into the kernel:',
				],
				bullets: [
					'Hardware and operating system surfaces: the microphone, system audio, GPU, global shortcuts, pasting into other apps, menu bar items, and system notifications.',
					'Native libraries that cannot compile to WebAssembly, such as transcribe-cpp for local speech-to-text inference.',
					'Work needing more than 1 second of plugin CPU time per call, or continuous execution between calls.',
					'Secrets and security limits a plugin must never lift for itself, including API keys in local-core, outbound host checks on web requests, and Orb triggers owned by app-core.',
					'State that belongs to the device rather than a workspace, or that must keep answering while the plugin is turned off in the open folder.',
					'Work tied directly to a display frame or keystroke, because each plugin runs on its own thread and windows draw from the last view snapshot.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Noura desktop app showing the Calendar WebAssembly plugin with month and schedule views',
					caption:
						'Calendar uses the same views, object-types, inbox-sections, and commands capabilities available to external plugins, backed by ordinary files in the workspace folder.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'does-webassembly-cost-rust-its-speed',
				heading: 'Does WebAssembly throw away Rust’s speed?',
				paragraphs: [
					'Speech is a concrete example of that split. Audio capture and model inference sit in crates/speech in the kernel with no UI dependency, while dictation and transcription stay WebAssembly plugins that decide what to capture, where to write Markdown notes, and what to show in the interface. Neither plugin spawns a sidecar binary.',
					'That split also answers the common performance question. Wasmtime compiles each component to native machine code using Cranelift rather than interpreting bytecode. Meanwhile, the heavy work stays inside native Rust host crates: filesystem I/O, SQLite full-text search, wgpu rendering, PDF parsing, speech inference, and encryption. Plugins compute compact state transitions and UI node trees.',
					'Bounding those calls protects the desktop from runaway code. Each plugin gets a 256 MiB memory ceiling, 1 second of its own CPU work (enforced through epoch interruption), and 120 seconds of total wall time per call, plus up to 10,000 UI nodes and 64 nesting levels per view tree. app-core runs every plugin on its own thread, restarts its store after a trap, and stops a plugin until Noura restarts if it fails three times in a short window. The trade-off is that plugin views arrive asynchronously across a serialized tree rather than sharing frame memory with the UI loop, which is why keystroke-by-keystroke Markdown editing stays in native Rust inside editor-core and editor-egui.',
				],
			},
			{
				id: 'what-this-gives-users-and-authors',
				heading: 'What users and plugin authors get from this split',
				paragraphs: [
					'Each workspace lists its active plugins under enabled_plugins in .noura/workspace.yaml. Switch off Tasks, Projects, Calendar, Dictation, Transcription, and AI on a writing folder, and Noura works as a plain Markdown editor without those views, tools, or background hooks running.',
					'Developers can read the six built-in plugins as working examples. When a team wants a different project board or a custom CRM object type, it does not have to fork the desktop app or ask for private host hooks. It builds against the same WIT file, uses the same native widget kit, and exposes AI tools that crates/mcp-server automatically publishes as plugin-prefixed names like tasks.list under the same device approvals. Turning the plugin off drops its MCP tools immediately.',
					'Download Noura for macOS, Windows, or Linux to inspect the six built-in plugins inside Settings > Plugins, or browse crates/plugins/ and sdk/typescript in the MIT repository to write your own component against the exact same host.',
				],
			},
		],
		takeaways: [
			'Noura’s six built-in features (tasks, projects, calendar, dictation, transcription, and ai) run as wasm32-wasip2 WebAssembly components in Wasmtime 48.0.12 alongside third-party plugins.',
			'Heavy native work stays in Rust host crates behind capability checks, so plugins run bounded logic (256 MiB memory, 1 s CPU, 120 s wall time per call) without blocking the UI thread.',
			'Per-device approvals live outside workspace files, and turning off a plugin in .noura/workspace.yaml stops its views, commands, and MCP tools for that folder.',
		],
		relatedLinks: [
			{ label: 'Explore Plugins', href: '/product/plugins/' },
			{ label: 'Explore Tasks', href: '/product/tasks/' },
			{ label: 'Developers guide', href: '/solutions/developers/' },
		],
		faqs: [
			{
				question: 'Do built-in plugins get hidden access that third-party plugins lack?',
				answer:
					'No. Built-in and third-party plugins compile to the same wasm32-wasip2 target, link against noura:plugin@0.1.0, render through the same app-ui widget kit, and pass identical capability checks in plugin-host. The only difference is that built-in plugins ship inside the signed app and start pre-approved at launch.',
			},
			{
				question: 'Why is crates/speech in the kernel while dictation and transcription are plugins?',
				answer:
					'Audio hardware access, system audio capture, global shortcuts, pasting into other apps, and the native transcribe-cpp library sit outside what WebAssembly can provide safely. Putting the engine in crates/speech exposes a reusable capability to any approved plugin while keeping product behavior in WebAssembly.',
			},
			{
				question: 'Can a third-party plugin run automatically when I open a shared workspace?',
				answer:
					'No. Although .noura/workspace.yaml lists which plugin IDs a workspace enables, capability approvals live strictly in your device’s app data. A plugin listed in a synced or shared folder runs nothing until you install and approve it on that device.',
			},
			{
				question: 'What languages can I use to write a Noura plugin?',
				answer:
					'You can write plugins in Rust with plugin-sdk (compiling directly to wasm32-wasip2) or in TypeScript with sdk/typescript and jco. Any language capable of targeting the WebAssembly Component Model and noura:plugin@0.1.0 WIT interface works on the same host.',
			},
		],
	},
	fr: {
		slug: 'why-every-feature-is-a-webassembly-plugin',
		title: 'Pourquoi chaque fonction de Noura est une extension WebAssembly',
		metaTitle: 'Chaque fonction de Noura est une extension WebAssembly | Noura',
		description:
			'Noura garde un noyau Rust compact et livre Tâches, Projets, Calendrier, Dictée, Transcription et IA en extensions WebAssembly isolées et remplaçables.',
		category: 'Architecture',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 décembre 2026',
		readingTime: '6 min de lecture',
		author: 'L’équipe Noura',
		lead: 'La plupart des applications de bureau ajoutent une API d’extensions en marge d’un bloc monolithique. Les modules tiers reçoivent quelques points d’entrée limités pendant que les fonctions intégrées gardent un accès privé à la base de données, aux fichiers et à l’interface. Noura suit la voie inverse : un noyau Rust réduit gère les fichiers, la recherche et l’éditeur Markdown, tandis que Tâches, Projets, Calendrier, Dictée, Transcription et IA sont compilées en composants WebAssembly sur la même frontière de permissions que les extensions tierces.',
		heroVisual: {
			src: '/blog/why-every-feature-is-a-webassembly-plugin.webp',
			alt: 'Carte Extensions listant Tâches, Calendrier, Projets, Orbs et Transcription en modules WebAssembly isolés',
			caption:
				'L’extension Tâches est compilée en composant WebAssembly depuis crates/plugins/tasks et s’affiche avec les composants egui natifs tout en écrivant du Markdown ordinaire.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'a-small-core-and-six-plugins',
				heading: 'Un noyau Rust compact et six extensions intégrées',
				paragraphs: [
					'Le noyau Rust de Noura tient en cinq crates, plus un moteur vocal natif pour le matériel audio : workspace-format assure la validation des schémas et la sérialisation Markdown déterministe sans accès disque ni base de données ; local-core gère la résolution sûre des chemins, les écritures atomiques, l’index SQLite plein texte, la surveillance des fichiers et les identifiants du système ; app-core porte le comportement produit et l’état des vues ; editor-core tient le tampon Markdown et les règles d’affichage ; enfin, app-ui dessine les écrans et la trousse de composants pour les extensions.',
					'Tout le reste vit en dehors du noyau, dans crates/plugins/. Six extensions intégrées accompagnent aujourd’hui l’application de bureau : tasks, projects, calendar, dictation, transcription et ai. Chacune est compilée vers la cible WebAssembly wasm32-wasip2 contre l’interface WIT noura:plugin@0.1.0, puis exécutée dans wasmtime 48.0.12.',
					'Les auteurs externes visent exactement le même contrat. En Rust, ils s’appuient sur plugin-sdk ; en TypeScript, sur les paquets de sdk/typescript avec jco pour produire un composant compatible. Aucune API privée n’est réservée aux modules officiels.',
				],
				diagram: {
					src: '/blog/diagrams/wasm-plugin-manifest-fr.webp',
					alt: 'Manifeste plugin.toml minimal pour Tasks et fonctionnement des contrôles de permissions, vues egui natives et objets Markdown dans plugin-host',
					caption: 'Chaque extension déclare ses permissions dans plugin.toml. plugin-host les vérifie à chaque appel avant d’afficher les composants natifs ou d’écrire sur disque.',
					width: 1840,
					height: 880,
				},
			},
			{
				id: 'same-sandbox-for-everyone',
				heading: 'Une seule frontière de permissions pour tout le monde',
				paragraphs: [
					'Les imports WASI sont volontairement bloqués pour chaque extension. Un composant ne reçoit ni accès direct au système de fichiers ni socket réseau : il peut uniquement appeler les interfaces noura:plugin correspondant aux permissions déclarées dans plugin.toml et approuvées sur l’appareil. Les écritures passent par l’interface objects, qui contrôle les schémas enregistrés, vérifie la révision attendue et interdit les dossiers protégés comme .noura, .git, node_modules et target.',
					'Les réglages suivent la même règle via l’interface config, sans permission additionnelle ni chemin brut. Les réglages propres à un espace sont enregistrés en YAML dans .noura/settings/ pour suivre la synchronisation des notes, tandis que les préférences d’appareil restent dans les données locales de l’application.',
					'Aucune approbation de sécurité n’entre dans les fichiers de l’espace. Ouvrir un dossier partagé qui cite une extension dans .noura/workspace.yaml n’exécute rien sur un ordinateur où vous ne l’avez pas approuvée. La seule différence pour les extensions intégrées concerne l’installation : livrées dans le même binaire signé que le noyau, elles démarrent avec leurs permissions approuvées d’avance. Révoquer une permission dans Réglages > Extensions demeure toutefois acquis lors des mises à jour, et toute extension tierce qui demande de nouvelles permissions ou de nouveaux outils IA en lecture seule attend votre validation.',
				],
				table: {
					headers: ['Noyau', 'Extensions intégrées', 'Extensions tierces'],
					rows: [
						[
							'Crates Rust natives compilées dans le binaire',
							'Six composants wasm32-wasip2 livrés sous crates/plugins/',
							'Composants wasm32-wasip2 installés depuis un dossier ou GitHub',
						],
						[
							'Accès direct au système, GPU, audio, SQLite et trousseau',
							'Bac à sable Wasmtime ; accès fichiers et réseau WASI bloqués',
							'Bac à sable Wasmtime ; accès fichiers et réseau WASI bloqués',
						],
						[
							'Aucune invite d’approbation ; socle de confiance',
							'Approuvées au lancement avec l’application signée ; révocation conservée',
							'Approbation explicite par appareil avant installation et ajout de droits',
						],
						[
							'Toujours actif pour chaque espace ouvert',
							'Activables par dossier via enabled_plugins dans .noura/workspace.yaml',
							'Activables par dossier via enabled_plugins dans .noura/workspace.yaml',
						],
						[
							'Affiche les pixels directement via eframe et wgpu',
							'Renvoie des arbres d’interface dessinés par la trousse app-ui',
							'Renvoie des arbres d’interface dessinés par la trousse app-ui',
						],
						[
							'Définit les contrats WIT et applique les contrôles',
							'Utilise noura:plugin@0.1.0 via plugin-sdk',
							'Utilise noura:plugin@0.1.0 via plugin-sdk ou sdk/typescript',
						],
					],
				},
			},
			{
				id: 'six-limits-that-push-code-into-the-kernel',
				heading: 'Les six limites qui font passer du code dans le noyau',
				paragraphs: [
					'Construire un espace de travail complet derrière un bac à sable impose une règle claire entre le code noyau et le WebAssembly. Dans Noura, toute nouvelle fonction démarre comme une extension sur les interfaces existantes. Si un service existe déjà côté noyau sans interface exposée, nous ajoutons un appel protégé par permission dans plugin.wit (c’est ainsi que l’interface events a permis à Transcription de déclencher des Orbs). Lorsque le bac à sable lui-même atteint une limite, nous ajoutons un moteur noyau sans interface graphique derrière une permission ouverte aussi aux extensions tierces.',
					'Six limites précises justifient le passage dans le noyau :',
				],
				bullets: [
					'Le matériel et les surfaces du système : microphone, audio système, GPU, raccourcis globaux, collage dans d’autres applications, barre de menus et notifications.',
					'Les bibliothèques natives non compilables en WebAssembly, comme transcribe-cpp pour la reconnaissance vocale locale.',
					'Les traitements demandant plus d’une seconde de temps CPU par appel ou une exécution continue entre deux appels.',
					'Les secrets et garde-fous qu’une extension ne doit jamais pouvoir contourner : clés API dans local-core, vérifications d’hôtes réseau et déclencheurs d’Orbs gérés par app-core.',
					'Les états liés à l’appareil plutôt qu’à un espace, ou qui doivent continuer à répondre lorsque l’extension est désactivée dans le dossier ouvert.',
					'Le travail synchrone d’une image ou d’une frappe clavier, chaque extension tournant sur son propre fil d’exécution pendant que la fenêtre dessine la dernière vue prête.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'L’application Noura affichant l’extension WebAssembly Calendrier avec ses vues mensuelles et d’agenda',
					caption:
						'Calendrier emploie les mêmes permissions views, object-types, inbox-sections et commands que les extensions externes, appuyées sur les fichiers ordinaires du dossier.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'does-webassembly-cost-rust-its-speed',
				heading: 'WebAssembly fait-il perdre la vitesse de Rust ?',
				paragraphs: [
					'Les fonctions vocales montrent ce découpage. La capture audio et l’inférence des modèles résident dans crates/speech au sein du noyau, sans dépendance d’interface, tandis que dictation et transcription restent des extensions WebAssembly qui décident quoi capter, quelles notes Markdown écrire et quoi afficher. Aucune extension ne lance de processus externe.',
					'Ce découpage répond aussi à la question des performances. Wasmtime compile chaque composant en code machine natif via Cranelift au lieu d’interpréter du bytecode. Tout le travail lourd reste exécuté dans des crates Rust natives : entrées-sorties disque, recherche plein texte SQLite, rendu wgpu, lecture PDF, reconnaissance vocale et chiffrement. Les extensions ne calculent que des transitions d’état et des arbres de vues compacts.',
					'Des plafonds stricts protègent la fenêtre principale contre tout blocage. Chaque extension est limitée à 256 Mio de mémoire, 1 seconde de travail CPU (interruption par époque) et 120 secondes de durée totale par appel, avec au plus 10 000 nœuds et 64 niveaux de profondeur par arbre d’interface. app-core exécute chaque extension sur son propre fil, réinitialise son contexte en cas d’erreur et la coupe jusqu’au redémarrage de Noura après trois échecs rapprochés. La contrepartie : les vues d’extension arrivent de manière asynchrone sous forme d’arbre sérialisé, raison pour laquelle la frappe en temps réel dans l’éditeur Markdown reste en Rust natif dans editor-core et editor-egui.',
				],
			},
			{
				id: 'what-this-gives-users-and-authors',
				heading: 'Ce que ce découpage apporte aux utilisateurs et aux auteurs',
				paragraphs: [
					'Chaque espace liste ses extensions actives sous enabled_plugins dans .noura/workspace.yaml. Désactivez Tâches, Projets, Calendrier, Dictée, Transcription et IA dans un dossier d’écriture, et Noura redevient un éditeur Markdown local sans ces vues, ces outils ni crochets en arrière-plan.',
					'Les développeurs peuvent aussi lire les six extensions intégrées comme exemples concrets. Une équipe qui souhaite un autre tableau de suivi ou un nouveau type d’objet métier n’a ni à modifier l’application ni à négocier des accès privés. Elle cible le même fichier WIT, profite de la même trousse de composants natifs et expose des outils IA que crates/mcp-server publie automatiquement sous un nom préfixé par l’extension, comme tasks.list, selon les mêmes approbations locales. Dès que l’extension est désactivée, ses outils MCP disparaissent.',
					'Téléchargez Noura sur macOS, Windows ou Linux pour explorer les six extensions dans Réglages > Extensions, ou parcourez crates/plugins/ et sdk/typescript dans le dépôt MIT pour écrire votre propre composant sur le même hôte.',
				],
			},
		],
		takeaways: [
			'Les six fonctions intégrées de Noura (tasks, projects, calendar, dictation, transcription et ai) tournent en composants WebAssembly wasm32-wasip2 dans Wasmtime 48.0.12 comme les extensions tierces.',
			'Le travail lourd reste dans des crates Rust natives derrière des permissions explicites ; chaque appel d’extension est plafonné à 256 Mio de mémoire, 1 s de CPU et 120 s au total sans bloquer la fenêtre.',
			'Les approbations vivent hors des fichiers de l’espace, et désactiver une extension dans .noura/workspace.yaml coupe aussitôt ses vues, ses commandes et ses outils MCP.',
		],
		relatedLinks: [
			{ label: 'Découvrir les extensions', href: '/fr/product/plugins/' },
			{ label: 'Découvrir Tâches', href: '/fr/product/tasks/' },
			{ label: 'Guide développeurs', href: '/fr/solutions/developers/' },
		],
		faqs: [
			{
				question:
					'Les extensions intégrées ont-elles des accès cachés refusés aux modules tiers ?',
				answer:
					'Non. Toutes les extensions visent la cible wasm32-wasip2, utilisent l’interface noura:plugin@0.1.0, dessinent avec la trousse app-ui et passent les mêmes vérifications dans plugin-host. Seule leur installation diffère : livrées avec le binaire signé, les six extensions intégrées démarrent pré-approuvées.',
			},
			{
				question:
					'Pourquoi crates/speech vit-il dans le noyau alors que dictation et transcription sont des extensions ?',
				answer:
					'L’accès au microphone, à l’audio système, aux raccourcis globaux, au collage externe et à la bibliothèque native transcribe-cpp dépasse ce qu’un bac à sable WebAssembly sait offrir. Placer ce moteur dans crates/speech ouvre une permission réutilisable à toute extension approuvée tout en laissant la logique produit en WebAssembly.',
			},
			{
				question:
					'Une extension tierce peut-elle s’exécuter toute seule en ouvrant un dossier partagé ?',
				answer:
					'Non. Le fichier .noura/workspace.yaml indique seulement quelles extensions sont activées pour le dossier, tandis que les approbations restent dans les données locales de votre appareil. Aucune extension inconnue ou non approuvée ne s’exécute sur votre poste.',
			},
			{
				question: 'Quels langages permettent d’écrire une extension Noura ?',
				answer:
					'Vous pouvez utiliser Rust avec plugin-sdk (compilation directe vers wasm32-wasip2) ou TypeScript avec sdk/typescript et jco. Tout langage capable de produire un composant WebAssembly conforme à noura:plugin@0.1.0 fonctionne sur le même hôte.',
			},
		],
	},
	es: {
		slug: 'why-every-feature-is-a-webassembly-plugin',
		title: 'Por qué cada función de Noura es un plugin WebAssembly',
		metaTitle: 'Por qué cada función de Noura es un plugin WebAssembly | Noura',
		description:
			'Noura mantiene un núcleo compacto en Rust y entrega Tareas, Proyectos, Calendario, Dictado, Transcripción e IA como plugins WebAssembly aislados en una sola interfaz.',
		category: 'Arquitectura',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 de diciembre de 2026',
		readingTime: '6 min de lectura',
		author: 'Equipo de Noura',
		lead: 'La mayoría de las aplicaciones de escritorio acoplan una API de plugins a un costado de un monolito. Las extensiones de terceros reciben puntos de enganche limitados mientras las funciones integradas conservan acceso privado a la base de datos, al sistema de archivos y a la interfaz. Noura sigue el camino contrario: un núcleo compacto en Rust maneja archivos, búsqueda y el editor Markdown, mientras Tareas, Proyectos, Calendario, Dictado, Transcripción e IA se compilan como componentes WebAssembly bajo exactamente la misma frontera de capacidades que el código de terceros.',
		heroVisual: {
			src: '/blog/why-every-feature-is-a-webassembly-plugin.webp',
			alt: 'Tarjeta de Plugins listando Tareas, Calendario, Proyectos, Orbs y Transcripción como módulos WebAssembly aislados',
			caption:
				'Tareas se compila como componente WebAssembly desde crates/plugins/tasks y se dibuja con el kit nativo de widgets egui mientras escribe archivos Markdown comunes.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'a-small-core-and-six-plugins',
				heading: 'Un núcleo compacto en Rust y seis plugins integrados',
				paragraphs: [
					'El núcleo en Rust de Noura consta de cinco crates, más un motor nativo de voz para el hardware de audio: workspace-format valida esquemas y serializa Markdown de forma determinista sin dependencias de disco ni base de datos; local-core resuelve rutas seguras, hace escrituras atómicas, mantiene el índice SQLite de texto completo, observa archivos y gestiona credenciales del sistema; app-core coordina el comportamiento del producto y el estado de las vistas; editor-core controla el búfer Markdown y las reglas de revelado; y app-ui dibuja las pantallas y el kit de widgets de los plugins.',
					'Todo lo que la gente suele tratar como funciones básicas vive fuera de ese núcleo, en crates/plugins/. Hoy la aplicación de escritorio incluye seis plugins integrados: tasks, projects, calendar, dictation, transcription y ai. Cada uno compila hacia el destino de componentes WebAssembly wasm32-wasip2 contra la interfaz WIT noura:plugin@0.1.0 y corre dentro de wasmtime 48.0.12.',
					'Los autores externos apuntan exactamente al mismo contrato. Quienes escriben en Rust usan plugin-sdk, y quienes usan TypeScript trabajan con los paquetes de sdk/typescript y jco para emitir un componente compatible. No existe una segunda API privilegiada reservada al código oficial.',
				],
				diagram: {
					src: '/blog/diagrams/wasm-plugin-manifest-es.webp',
					alt: 'Manifiesto mínimo plugin.toml de capacidades para Tasks junto a cómo plugin-host valida llamadas en la frontera, dibuja vistas nativas en egui y guarda objetos Markdown',
					caption:
						'Cada plugin integrado o de terceros declara sus capacidades en plugin.toml. plugin-host comprueba esos permisos en cada llamada antes de dibujar widgets nativos o escribir archivos.',
					width: 1840,
					height: 880,
				},
			},
			{
				id: 'same-sandbox-for-everyone',
				heading: 'Una sola frontera de capacidades para código oficial y de terceros',
				paragraphs: [
					'Cada plugin corre con las importaciones WASI bloqueadas. Un componente no recibe acceso directo al sistema de archivos ni sockets de red sin filtro; solo puede invocar las interfaces noura:plugin respaldadas por las capacidades declaradas en plugin.toml y aprobadas en este dispositivo. Escribir archivos pasa por la interfaz objects, que aplica los esquemas registrados, comprueba revisiones y bloquea carpetas restringidas como .noura, .git, node_modules y target.',
					'Los ajustes siguen la misma separación a través de la interfaz config, sin pedir capacidades extra ni rutas crudas. Los ajustes del plugin ligados al espacio de trabajo se guardan en YAML dentro de .noura/settings/ para sincronizarse junto a tus notas, mientras las preferencias del dispositivo viven en los datos locales de la aplicación y nunca salen de la computadora.',
					'Las aprobaciones de capacidades nunca viven dentro de los archivos del espacio. Abrir una carpeta compartida que lista un plugin en .noura/workspace.yaml no ejecuta nada de ese plugin en un equipo donde no lo aprobaste. La única diferencia con los plugins integrados está en la instalación: como viajan dentro del mismo binario firmado que el núcleo, Noura los instala al iniciar con sus capacidades declaradas ya aprobadas. Aun así, revocar un permiso en Ajustes > Plugins se mantiene en futuras actualizaciones, y las actualizaciones de terceros que piden nuevas capacidades o nuevas herramientas de IA de solo lectura siempre se pausan para revisión.',
				],
				table: {
					headers: ['Núcleo', 'Plugins integrados', 'Plugins de terceros'],
					rows: [
						[
							'Crates nativas de Rust compiladas dentro del binario de escritorio',
							'Seis componentes wasm32-wasip2 distribuidos en crates/plugins/',
							'Componentes wasm32-wasip2 instalados desde una carpeta o release de GitHub',
						],
						[
							'Acceso directo al sistema, GPU, audio, SQLite y almacén de credenciales',
							'Aislados en Wasmtime; sistema de archivos y sockets WASI bloqueados',
							'Aislados en Wasmtime; sistema de archivos y sockets WASI bloqueados',
						],
						[
							'Sin aviso de aprobación de plugin; forma el entorno confiable',
							'Preaprobados al iniciar dentro de la app firmada; las revocaciones persisten',
							'Aviso explícito de aprobación por dispositivo al instalar y al pedir permisos nuevos',
						],
						[
							'Siempre activo en cualquier espacio abierto',
							'Se activan por carpeta mediante enabled_plugins en .noura/workspace.yaml',
							'Se activan por carpeta mediante enabled_plugins en .noura/workspace.yaml',
						],
						[
							'Dibuja píxeles directamente con eframe y wgpu',
							'Devuelve árboles de interfaz validados que dibuja el kit de widgets app-ui',
							'Devuelve árboles de interfaz validados que dibuja el kit de widgets app-ui',
						],
						[
							'Define interfaces WIT públicas y comprueba capacidades',
							'Usa noura:plugin@0.1.0 con plugin-sdk',
							'Usa noura:plugin@0.1.0 con plugin-sdk o sdk/typescript',
						],
					],
				},
			},
			{
				id: 'six-limits-that-push-code-into-the-kernel',
				heading: 'Los seis límites que llevan código al núcleo',
				paragraphs: [
					'Construir un espacio de trabajo real dentro de un sandbox obliga a trazar una regla clara entre lo que va en crates de Rust del núcleo y lo que va en WebAssembly. En Noura, toda función nueva nace como plugin sobre las interfaces existentes. Si necesita un servicio del host que existe sin interfaz, añadimos una llamada protegida por capacidad en plugin.wit (así se añadió la interfaz events para que Transcripción pudiera disparar Orbs). Si el sandbox en sí no puede ofrecer algo, construimos un motor en el núcleo sin interfaz detrás de una capacidad que los plugins de terceros también pueden usar.',
					'Solo seis límites concretos llevan código al núcleo:',
				],
				bullets: [
					'Hardware y superficies del sistema operativo: micrófono, audio del sistema, GPU, atajos globales, pegado en otras aplicaciones, barra de menús y notificaciones del sistema.',
					'Bibliotecas nativas que no compilan a WebAssembly, como transcribe-cpp para la inferencia local de voz a texto.',
					'Trabajo que necesita más de 1 segundo de CPU de plugin por llamada, o ejecución continua entre llamadas.',
					'Secretos y límites de seguridad que un plugin nunca debe poder levantarse a sí mismo, como claves API en local-core, comprobaciones de hosts salientes en peticiones web y disparadores de Orbs administrados por app-core.',
					'Estado que pertenece al dispositivo y no al espacio de trabajo, o que debe seguir respondiendo cuando el plugin está apagado en la carpeta abierta.',
					'Trabajo atado de forma directa a un fotograma de pantalla o a cada pulsación de tecla, porque cada plugin corre en su propio hilo y la ventana dibuja la última instantánea de vista.',
				],
				figure: {
					src: '/screens/calendar.webp',
					alt: 'Aplicación de escritorio Noura mostrando el plugin WebAssembly Calendario con vistas mensual y de agenda',
					caption:
						'Calendario usa las mismas capacidades views, object-types, inbox-sections y commands disponibles para plugins externos, respaldado por archivos comunes en la carpeta del espacio.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'does-webassembly-cost-rust-its-speed',
				heading: '¿WebAssembly sacrifica la velocidad de Rust?',
				paragraphs: [
					'La voz es un buen ejemplo de esa separación. La captura de audio y la inferencia de modelos viven en crates/speech dentro del núcleo sin dependencia de interfaz, mientras dictation y transcription siguen siendo plugins WebAssembly que deciden qué capturar, dónde escribir notas Markdown y qué mostrar en pantalla. Ningún plugin lanza procesos externos.',
					'Esa separación también responde a la duda habitual sobre rendimiento. Wasmtime compila cada componente a código máquina nativo con Cranelift en lugar de interpretar bytecode. Mientras tanto, el trabajo pesado permanece en crates nativas de Rust del host: E/S de disco, búsqueda de texto completo en SQLite, renderizado wgpu, lectura de PDF, inferencia de voz y cifrado. Los plugins calculan transiciones de estado compactas y árboles de nodos de interfaz.',
					'Poner techo a esas llamadas protege la aplicación de código descontrolado. Cada plugin tiene un límite de 256 MiB de memoria, 1 segundo de trabajo propio de CPU (controlado por interrupción de épocas) y 120 segundos de tiempo total por llamada, además de un máximo de 10,000 nodos de interfaz y 64 niveles de anidamiento por árbol de vista. app-core ejecuta cada plugin en su propio hilo, reinicia su almacén tras un fallo y detiene un plugin hasta reiniciar Noura si falla tres veces en un periodo corto. La contrapartida es que las vistas de plugins llegan de forma asíncrona mediante un árbol serializado en vez de compartir memoria de fotogramas con el bucle de interfaz, razón por la cual la edición tecla por tecla en Markdown se queda en Rust nativo dentro de editor-core y editor-egui.',
				],
			},
			{
				id: 'what-this-gives-users-and-authors',
				heading: 'Qué ganan los usuarios y autores de plugins con esta separación',
				paragraphs: [
					'Cada espacio lista sus plugins activos bajo enabled_plugins en .noura/workspace.yaml. Si apagas Tareas, Proyectos, Calendario, Dictado, Transcripción e IA en una carpeta de escritura, Noura funciona como un editor Markdown sencillo sin cargar esas vistas, herramientas ni procesos en segundo plano.',
					'Los desarrolladores pueden leer los seis plugins integrados como ejemplos funcionales. Si un equipo quiere otro tablero de proyectos o un tipo de objeto CRM propio, no tiene que bifurcar la aplicación ni pedir hooks privados al host. Compila contra el mismo archivo WIT, usa el mismo kit de widgets nativo y expone herramientas de IA que crates/mcp-server publica de forma automática con el prefijo del plugin, como tasks.list, bajo las mismas aprobaciones del dispositivo. Al desactivar el plugin, sus herramientas MCP desaparecen de inmediato.',
					'Descarga Noura para macOS, Windows o Linux para revisar los seis plugins integrados en Ajustes > Plugins, o explora crates/plugins/ y sdk/typescript en el repositorio MIT para escribir tu propio componente sobre el mismo host.',
				],
			},
		],
		takeaways: [
			'Las seis funciones integradas de Noura (tasks, projects, calendar, dictation, transcription y ai) corren como componentes WebAssembly wasm32-wasip2 en Wasmtime 48.0.12 junto a plugins de terceros.',
			'El trabajo pesado nativo se queda en crates de Rust del host detrás de comprobaciones de capacidades, de modo que cada plugin corre lógica acotada (256 MiB de memoria, 1 s de CPU y 120 s totales por llamada) sin bloquear el hilo de interfaz.',
			'Las aprobaciones por dispositivo viven fuera de los archivos del espacio, y desactivar un plugin en .noura/workspace.yaml detiene sus vistas, comandos y herramientas MCP en esa carpeta.',
		],
		relatedLinks: [
			{ label: 'Explorar Plugins', href: '/es/product/plugins/' },
			{ label: 'Explorar Tareas', href: '/es/product/tasks/' },
			{ label: 'Guía para desarrolladores', href: '/es/solutions/developers/' },
		],
		faqs: [
			{
				question:
					'¿Los plugins integrados tienen accesos ocultos que faltan a los plugins de terceros?',
				answer:
					'No. Tanto los plugins integrados como los de terceros compilan al mismo destino wasm32-wasip2, enlazan contra noura:plugin@0.1.0, dibujan con el mismo kit de widgets app-ui y pasan las mismas comprobaciones de capacidades en plugin-host. La única diferencia es que los plugins integrados vienen dentro de la app firmada y arrancan preaprobados.',
			},
			{
				question:
					'¿Por qué crates/speech está en el núcleo mientras dictation y transcription son plugins?',
				answer:
					'El acceso al hardware de audio, la captura del audio del sistema, los atajos globales, el pegado en otras aplicaciones y la biblioteca nativa transcribe-cpp están fuera de lo que WebAssembly puede ofrecer de forma segura. Colocar el motor en crates/speech expone una capacidad reutilizable para cualquier plugin aprobado mientras la lógica del producto se queda en WebAssembly.',
			},
			{
				question:
					'¿Un plugin de terceros puede ejecutarse automáticamente cuando abro un espacio compartido?',
				answer:
					'No. Aunque .noura/workspace.yaml indica qué IDs de plugins habilita un espacio, las aprobaciones de capacidades viven estrictamente en los datos locales de tu dispositivo. Un plugin listado en una carpeta sincronizada o compartida no ejecuta nada hasta que lo instalas y apruebas en ese equipo.',
			},
			{
				question: '¿Qué lenguajes puedo usar para escribir un plugin de Noura?',
				answer:
					'Puedes escribir plugins en Rust con plugin-sdk (compilando directamente a wasm32-wasip2) o en TypeScript con sdk/typescript y jco. Cualquier lenguaje capaz de apuntar al WebAssembly Component Model y a la interfaz WIT noura:plugin@0.1.0 funciona sobre el mismo host.',
			},
		],
	},
};
