import type { BlogPost } from '$lib/blog-posts';
import type { Locale } from '$lib/i18n';

export const post: Record<Locale, BlogPost> = {
	en: {
		slug: 'connect-claude-cursor-local-llms-to-markdown-via-mcp',
		title: 'Connect Claude, Cursor, and local LLMs to your workspace with MCP',
		metaTitle: 'Connect Claude, Cursor, and local LLMs via MCP | Noura',
		description:
			'Connect Claude Desktop, Cursor, or local Ollama models to your Noura Markdown workspace over stdio with MCP. Seven kernel tools, plugin tools, and disk safety.',
		category: 'Guide',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: 'December 19, 2026',
		readingTime: '7 min read',
		author: 'Noura Team',
		lead: 'Local notes only get an AI so far if your tasks, calendar, and transcripts still sit behind cloud APIs. Noura keeps all of them in one Markdown folder and exposes them to Claude Desktop, Cursor, or any MCP client over local stdio, while letting you run Ollama or your own API keys inside Noura with no cloud connector in the middle.',
		heroVisual: {
			src: '/blog/connect-claude-cursor-local-llms-to-markdown-via-mcp.webp',
			alt: 'Claude, Cursor, and Ollama connecting over local stdio through noura mcp to notes.md and tasks.md',
			caption:
				'Noura exposes the same local Rust workspace services to its built-in AI chat, Orbs, and external MCP clients over stdio.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'local-stdio-mcp-server',
				heading: 'Local stdio access instead of cloud connectors',
				paragraphs: [
					'Noura ships a built-in Model Context Protocol (MCP) server for one workspace folder at a time. Run it through the desktop binary with noura mcp --workspace /path/to/folder, or use the standalone noura-mcp binary. Both share the same crates/mcp-server implementation and call the exact same app-core services as the desktop UI.',
					'Because the client launches Noura as a local subprocess over stdio, no remote relay or OAuth connector sits in the middle. Every write reaches disk durably before the MCP tool replies. Stdout carries MCP protocol frames only, while warnings, errors, and RUST_LOG diagnostics (defaulting to warn) go to stderr so client logs capture them.',
					'You can pass --app-data /path/to/app-data to override the device profile directory when running headless or testing separate plugin approvals.',
				],
			},
			{
				id: 'kernel-and-plugin-tools',
				heading: 'Seven kernel tools plus enabled plugin tools',
				paragraphs: [
					'The MCP server answers initialize and registers seven kernel tools immediately, before plugin workers finish loading. That way search, reads, edits, and link queries work right away while the first tool listing or plugin call waits for enabled plugins to come up.',
					'Every enabled plugin also exports its approved tools under <plugin_id>.<tool_name>, such as tasks.list or tasks.create, using the plugin’s JSON Schema and this device’s approved capabilities. If a plugin declares a name that collides with a kernel tool, the kernel tool wins. Disabling or uninstalling a plugin removes its tools and sends notifications/tools/list_changed to the client.',
					'The four read/link lookups (workspace.read, links.backlinks, links.outgoing, and links.unlinked) require either id or path; passing neither or both returns id_or_path_required. Updates through notes.update require expected_revision, which is the BLAKE3 hash returned by workspace.read, so concurrent edits from another editor cannot be overwritten silently.',
				],
				table: {
					headers: ['Tool', 'Kind', 'What it does'],
					rows: [
						[
							'workspace.search',
							'Kernel tool',
							'Searches notes and files as plain text with prefix matching; filters by type, folder, or tag.',
						],
						[
							'workspace.read',
							'Kernel tool',
							'Reads a note, task, project, or Markdown file by id or path, returning properties, body, and revision.',
						],
						[
							'notes.create',
							'Kernel tool',
							'Creates a new Markdown note whose filename comes from title in the chosen folder.',
						],
						[
							'notes.update',
							'Kernel tool',
							'Updates title, body, or properties (null removes a key) only if expected_revision still matches.',
						],
						[
							'links.backlinks',
							'Kernel tool (read-only)',
							'Lists notes linking to a file with surrounding context or property name.',
						],
						[
							'links.outgoing',
							'Kernel tool (read-only)',
							'Lists links inside a note in order, including unresolved targets.',
						],
						[
							'links.unlinked',
							'Kernel tool (read-only)',
							'Lists up to 200 notes mentioning a title or alias without linking, plus a complete flag.',
						],
						[
							'<plugin_id>.<tool_name>',
							'Plugin tool',
							'Runs approved plugin actions such as tasks.list or tasks.create using each plugin’s JSON Schema.',
						],
					],
				},
			},
			{
				id: 'configure-claude-and-cursor',
				heading: 'Configure Claude Desktop, Cursor, and binary paths',
				paragraphs: [
					'Open Settings > External tools inside Noura to copy a prefilled configuration matching your installed executable. Click Test connection to launch that exact command as an MCP client would and verify the reported server name and version.',
					'For clients such as Claude Desktop or Cursor that accept a mcpServers JSON map, add the noura entry below and replace the workspace folder argument with your own path. Check the executable path for your operating system so the client can find the binary across restarts.',
				],
				diagram: {
					src: '/blog/diagrams/mcp-config-en.webp',
					alt: 'mcp.json configuration snippet for connecting Claude or Cursor to noura mcp alongside binary paths for macOS, Linux packages, AppImage, and Windows',
					caption: 'Point mcpServers at the installed Noura binary and your workspace folder path. On Linux AppImage, target the .AppImage file itself rather than the temporary mount.',
					width: 1840,
					height: 800,
				},
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Noura Tasks plugin showing structured tasks backed by plain Markdown files',
					caption:
						'When Tasks is enabled, connected MCP clients can call tasks.list and tasks.create against the same Markdown files shown in the desktop UI.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'ollama-and-byok-inside-noura',
				heading: 'Use local Ollama models or BYOK keys inside Noura',
				paragraphs: [
					'You can also keep AI inside Noura itself using AI chat and Orbs. New workspaces leave the Chat plugin turned off until you toggle it on under Settings > Plugins > Chat and add a provider.',
					'For offline inference, expand Local or custom under Settings > Plugins > Chat, pick Ollama or OpenAI-compatible, leave Address blank for Ollama to use http://localhost:11434/v1/, enter the model name, and click Save provider. With Ollama, workspace content stays on your machine.',
					'For cloud models, Noura bundles 303 text-capable providers from models.dev, including OpenAI, Anthropic, Google Gemini, and OpenRouter (plus ChatGPT Plus or Pro sign-in under OpenAI). Paste your API key into API key and click Save key. Keys live in your operating system credential store and never appear in workspace files, SQLite indexes, logs, sync snapshots, or plugins.',
				],
			},
			{
				id: 'safety-boundaries-and-errors',
				heading: 'Safety limits before you connect an external client',
				paragraphs: [
					'Connecting an external MCP client lets that app read and edit your selected workspace immediately, with no per-call confirmation prompt from Noura. Connect only clients you trust with that folder, and test new setups on a copy of your workspace first.',
					'Even with an external client connected, Noura still enforces disk boundaries on every call. It blocks access to .noura, rejects path traversal, refuses symlinks on mutation targets, and protects reserved filenames such as AGENTS.md.',
					'Failed calls return JSON with stable code and message fields, including id_or_path_required, plugin_disabled, plugin_not_installed, and tool_stopped if a worker exits before replying. If you prefer per-action approval prompts or taint tracking before data leaves the folder, run Orbs inside Noura instead using Ask first or Auto mode.',
				],
			},
		],
		takeaways: [
			'noura mcp and standalone noura-mcp share the same app-core services as the desktop app and write durably to disk before responding over stdio.',
			'Seven kernel tools register immediately, with BLAKE3 expected_revision checks on notes.update, plus approved plugin tools such as tasks.list.',
			'External MCP clients read and edit without per-call prompts, while Noura still blocks .noura, traversal paths, mutation symlinks, and AGENTS.md.',
		],
		relatedLinks: [
			{ label: 'Explore MCP server', href: '/product/mcp/' },
			{ label: 'Local AI guide', href: '/solutions/local-ai/' },
			{
				label: 'Interoperable context essay',
				href: '/blog/interoperable-context-needs-more-than-local-notes/',
			},
		],
		faqs: [
			{
				question: 'What is the difference between noura mcp and noura-mcp?',
				answer:
					'Both run the exact same MCP server implementation from crates/mcp-server over stdio for a single workspace folder. Use noura mcp if you already installed the desktop app, or noura-mcp if you want a standalone binary without the desktop executable.',
			},
			{
				question:
					'Can an MCP client silently overwrite edits I made in another editor?',
				answer:
					'No. notes.update requires the expected_revision BLAKE3 hash returned by workspace.read. If another app or text editor saved changes first, the update fails instead of overwriting your file.',
			},
			{
				question: 'Does Noura prompt me before each MCP tool call?',
				answer:
					'No. Once you configure and launch an external MCP client against a workspace, that client can read and modify files allowed by the boundary without per-call prompts. Only connect trusted apps. If you want approval dialogs, use Noura’s built-in AI chat and Orbs in Ask first or Auto mode.',
			},
			{
				question:
					'Where are API keys stored when I use BYOK providers alongside local Ollama?',
				answer:
					'API keys for providers such as OpenAI, Anthropic, Google Gemini, and OpenRouter stay in your operating system credential store. They are never written into workspace files, SQLite indexes, logs, sync snapshots, or plugins. Ollama connects locally at http://localhost:11434/v1/ with no key needed.',
			},
		],
	},
	fr: {
		slug: 'connect-claude-cursor-local-llms-to-markdown-via-mcp',
		title: 'Connecter Claude, Cursor et vos LLM locaux à votre espace via MCP',
		metaTitle: 'Connecter Claude, Cursor et Ollama via MCP | Noura',
		description:
			'Connectez Claude Desktop, Cursor ou Ollama à votre dossier Markdown Noura via MCP en stdio. Sept outils noyau, outils d’extensions et garde-fous disque.',
		category: 'Guide',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 décembre 2026',
		readingTime: '7 min de lecture',
		author: 'L’équipe Noura',
		lead: 'Des notes locales ne mènent pas loin une IA si vos tâches, votre calendrier et vos transcriptions restent derrière des API infonuagiques. Noura rassemble le tout dans un dossier Markdown et l’expose à Claude Desktop, Cursor ou tout client MCP en stdio local, tout en vous laissant utiliser Ollama ou vos propres clés API dans Noura sans connecteur externe.',
		heroVisual: {
			src: '/blog/connect-claude-cursor-local-llms-to-markdown-via-mcp.webp',
			alt: 'Claude, Cursor et Ollama reliés en local via stdio et noura mcp aux fichiers notes.md et tasks.md',
			caption:
				'Noura expose les mêmes services Rust locaux à son chat IA, à ses Orbs et aux clients MCP externes via stdio.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'local-stdio-mcp-server',
				heading: 'Un accès local par stdio plutôt que des connecteurs infonuagiques',
				paragraphs: [
					'Noura embarque un serveur Model Context Protocol (MCP) pour un dossier d’espace à la fois. Lancez-le depuis l’application avec noura mcp --workspace /path/to/folder, ou utilisez le binaire autonome noura-mcp. Tous deux partagent crates/mcp-server et appellent les mêmes services app-core que l’interface de bureau.',
					'Le client démarre Noura comme processus local via stdio, sans relais distant ni connecteur OAuth. Chaque écriture est confirmée sur disque avant que l’outil ne réponde. La sortie standard transporte uniquement les trames MCP ; les avertissements, erreurs et journaux RUST_LOG (warn par défaut) passent par stderr.',
					'Vous pouvez ajouter --app-data /path/to/app-data pour choisir un autre répertoire de profil matériel, par exemple pour tester des autorisations d’extensions séparées.',
				],
			},
			{
				id: 'kernel-and-plugin-tools',
				heading: 'Sept outils du noyau et les outils des extensions actives',
				paragraphs: [
					'Le serveur répond à initialize et déclare sept outils du noyau immédiatement, avant même que les extensions aient fini de démarrer. La recherche, la lecture, l’édition et l’analyse des liens fonctionnent donc dès l’ouverture, tandis que la première liste complète ou le premier appel à une extension attend son chargement.',
					'Chaque extension active expose aussi ses outils approuvés sous <plugin_id>.<tool_name>, comme tasks.list ou tasks.create, selon son schéma JSON et les autorisations accordées sur cet appareil. Si un nom entre en conflit avec un outil du noyau, celui du noyau l’emporte. Désactiver ou désinstaller une extension retire ses outils et envoie notifications/tools/list_changed au client.',
					'Les quatre outils workspace.read, links.backlinks, links.outgoing et links.unlinked exigent id ou path ; passer les deux ou aucun renvoie id_or_path_required. Toute mise à jour par notes.update réclame expected_revision, la signature BLAKE3 retournée par workspace.read, pour empêcher l’écrasement silencieux d’une modification faite ailleurs.',
				],
				table: {
					headers: ['Outil', 'Type', 'Ce qu’il fait'],
					rows: [
						[
							'workspace.search',
							'Outil du noyau',
							'Recherche en texte brut avec correspondance de préfixe ; filtre par type, dossier ou étiquette.',
						],
						[
							'workspace.read',
							'Outil du noyau',
							'Lit une note, tâche, projet ou fichier Markdown par id ou path, avec propriétés, corps et revision.',
						],
						[
							'notes.create',
							'Outil du noyau',
							'Crée une note Markdown dont le nom de fichier vient de title dans le dossier choisi.',
						],
						[
							'notes.update',
							'Outil du noyau',
							'Met à jour titre, corps ou propriétés (null supprime une clé) si expected_revision correspond encore.',
						],
						[
							'links.backlinks',
							'Outil du noyau (lecture seule)',
							'Liste les notes qui pointent vers un fichier avec l’extrait autour ou le nom de propriété.',
						],
						[
							'links.outgoing',
							'Outil du noyau (lecture seule)',
							'Liste les liens d’une note dans l’ordre, y compris les cibles non résolues.',
						],
						[
							'links.unlinked',
							'Outil du noyau (lecture seule)',
							'Liste jusqu’à 200 notes mentionnant un titre ou un alias sans lien, avec un indicateur complete.',
						],
						[
							'<plugin_id>.<tool_name>',
							'Outil d’extension',
							'Exécute les actions approuvées comme tasks.list ou tasks.create selon le schéma JSON de l’extension.',
						],
					],
				},
			},
			{
				id: 'configure-claude-and-cursor',
				heading: 'Configurer Claude Desktop, Cursor et les chemins d’exécutable',
				paragraphs: [
					'Ouvrez Réglages > Outils externes dans Noura pour copier une configuration préremplie avec votre exécutable installé. Lancez ensuite Tester la connexion : Noura exécute la commande exacte comme un client MCP et affiche le nom et la version du serveur.',
					'Pour les clients comme Claude Desktop ou Cursor qui lisent un objet JSON mcpServers, ajoutez l’entrée noura ci-dessous et remplacez le chemin du dossier de travail. Vérifiez le chemin du binaire pour votre système afin qu’il reste valide après un redémarrage.',
				],
				diagram: {
					src: '/blog/diagrams/mcp-config-fr.webp',
					alt: 'Exemple de fichier mcp.json pour connecter Claude ou Cursor à noura mcp avec les chemins d’exécutable sur macOS, Linux et Windows',
					caption: 'Indiquez le chemin du binaire Noura installé et celui de votre dossier. Avec un AppImage Linux, pointez vers le fichier .AppImage plutôt que vers le montage temporaire.',
					width: 1840,
					height: 800,
				},
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Extension Tâches de Noura affichant des tâches structurées enregistrées en Markdown',
					caption:
						'Quand Tâches est activée, les clients MCP connectés peuvent appeler tasks.list et tasks.create sur les mêmes fichiers Markdown que l’application.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'ollama-and-byok-inside-noura',
				heading: 'Utiliser Ollama en local ou vos clés API dans Noura',
				paragraphs: [
					'Vous pouvez aussi garder l’IA directement dans Noura via le chat et les Orbs. Les nouveaux espaces laissent l’extension Chat désactivée jusqu’à ce que vous l’activiez dans Réglages > Extensions > Chat et ajoutiez un fournisseur.',
					'Pour une inférence hors ligne, ouvrez Local ou personnalisé dans Réglages > Extensions > Chat, choisissez Ollama ou Compatible OpenAI, laissez Adresse vide pour pointer vers http://localhost:11434/v1/, saisissez le nom du modèle et cliquez sur Enregistrer le fournisseur. Avec Ollama, le contenu de votre espace ne quitte pas votre ordinateur.',
					'Pour les modèles hébergés, Noura inclut 303 fournisseurs texte issus de models.dev, dont OpenAI, Anthropic, Google Gemini et OpenRouter (ainsi que la connexion ChatGPT Plus ou Pro sous OpenAI). Collez votre clé dans Clé API et cliquez sur Enregistrer la clé. Les clés restent dans le gestionnaire d’identifiants du système et ne sont jamais écrites dans vos fichiers, l’index SQLite, les journaux, la synchronisation ou les extensions.',
				],
			},
			{
				id: 'safety-boundaries-and-errors',
				heading: 'Limites de sécurité avant de connecter un client externe',
				paragraphs: [
					'Connecter un client MCP externe donne à cette application le droit immédiat de lire et de modifier l’espace choisi, sans demande de confirmation par appel. Ne connectez que des clients de confiance, et faites un essai sur une copie de votre dossier si vous découvrez un nouvel outil.',
					'Même avec un client externe, Noura maintient ses garde-fous sur chaque opération disque. Il bloque l’accès à .noura, refuse toute traversée de répertoire, rejette les liens symboliques sur les cibles modifiées et protège les noms réservés comme AGENTS.md.',
					'Les erreurs reviennent en JSON avec les champs stables code et message, dont id_or_path_required, plugin_disabled, plugin_not_installed et tool_stopped si un processus s’arrête avant de répondre. Si vous voulez des confirmations action par action ou le suivi de contamination avant qu’une donnée ne sorte du dossier, passez par les Orbs intégrés à Noura en mode Demander d’abord ou Auto.',
				],
			},
		],
		takeaways: [
			'noura mcp et le binaire autonome noura-mcp partagent les mêmes services app-core que l’application et écrivent durablement sur disque avant de répondre en stdio.',
			'Sept outils du noyau sont enregistrés aussitôt, avec vérification BLAKE3 expected_revision sur notes.update, suivis des outils d’extensions comme tasks.list.',
			'Les clients MCP externes lisent et modifient sans confirmation par appel, mais Noura bloque toujours .noura, les traversées de chemins, les liens symboliques modifiables et AGENTS.md.',
		],
		relatedLinks: [
			{ label: 'Découvrir le serveur MCP', href: '/fr/product/mcp/' },
			{ label: 'Guide IA locale', href: '/fr/solutions/local-ai/' },
			{
				label: 'Essai sur le contexte interopérable',
				href: '/fr/blog/interoperable-context-needs-more-than-local-notes/',
			},
		],
		faqs: [
			{
				question: 'Quelle différence entre noura mcp et noura-mcp ?',
				answer:
					'Les deux exécutent exactement le même serveur MCP issu de crates/mcp-server via stdio pour un dossier d’espace donné. Utilisez noura mcp si l’application de bureau est déjà installée, ou noura-mcp si vous voulez un binaire autonome séparé.',
			},
			{
				question:
					'Un client MCP peut-il écraser en silence une modification faite dans un autre éditeur ?',
				answer:
					'Non. notes.update exige le condensat BLAKE3 expected_revision retourné par workspace.read. Si un autre éditeur a sauvegardé le fichier entre-temps, la mise à jour échoue au lieu d’écraser vos changements.',
			},
			{
				question:
					'Noura demande-t-il confirmation avant chaque appel d’outil MCP ?',
				answer:
					'Non. Une fois un client MCP externe configuré sur un espace, il lit et modifie les fichiers autorisés sans dialogue de validation à chaque appel. Ne connectez que des applications fiables. Pour des demandes de validation par action, utilisez le chat IA et les Orbs dans Noura en mode Demander d’abord ou Auto.',
			},
			{
				question:
					'Où sont stockées les clés API lorsque j’utilise des fournisseurs BYOK avec Ollama ?',
				answer:
					'Les clés API de fournisseurs comme OpenAI, Anthropic, Google Gemini et OpenRouter restent dans le gestionnaire d’identifiants du système d’exploitation. Elles n’entrent jamais dans vos fichiers de travail, l’index SQLite, les journaux, les instantanés de synchronisation ou les extensions. Ollama tourne en local sur http://localhost:11434/v1/ sans clé.',
			},
		],
	},
	es: {
		slug: 'connect-claude-cursor-local-llms-to-markdown-via-mcp',
		title: 'Conecta Claude, Cursor y modelos locales a tu espacio con MCP',
		metaTitle: 'Conecta Claude, Cursor y modelos locales con MCP | Noura',
		description:
			'Conecta Claude Desktop, Cursor o modelos locales de Ollama a tu espacio Markdown de Noura por stdio con MCP. Siete herramientas del núcleo, plugins y límites en disco.',
		category: 'Guía',
		publishedAt: '2026-12-19',
		updatedAt: '2026-12-19',
		publishedLabel: '19 de diciembre de 2026',
		readingTime: '7 min de lectura',
		author: 'Equipo de Noura',
		lead: 'Las notas locales alcanzan solo hasta cierto punto para una IA si tus tareas, tu calendario y tus transcripciones siguen detrás de API en la nube. Noura guarda todo en una sola carpeta Markdown y lo expone a Claude Desktop, Cursor o cualquier cliente MCP mediante stdio local, mientras te deja usar Ollama o tus propias claves de API dentro de Noura sin conectores en la nube de por medio.',
		heroVisual: {
			src: '/blog/connect-claude-cursor-local-llms-to-markdown-via-mcp.webp',
			alt: 'Claude, Cursor y Ollama conectándose localmente por stdio mediante noura mcp a notes.md y tasks.md',
			caption:
				'Noura expone los mismos servicios locales en Rust a su chat de IA integrado, a sus Orbs y a clientes MCP externos a través de stdio.',
			width: 1200,
			height: 630,
		},
		sections: [
			{
				id: 'local-stdio-mcp-server',
				heading: 'Acceso local por stdio en lugar de conectores en la nube',
				paragraphs: [
					'Noura incluye un servidor Model Context Protocol (MCP) integrado para una carpeta de espacio de trabajo a la vez. Ejecútalo desde el binario de escritorio con noura mcp --workspace /path/to/folder, o usa el binario independiente noura-mcp. Ambos comparten la misma implementación de crates/mcp-server y llaman exactamente a los mismos servicios de app-core que la aplicación de escritorio.',
					'Como el cliente lanza a Noura como un subproceso local sobre stdio, no hay ningún intermediario remoto ni conector OAuth en el medio. Cada escritura llega al disco de forma duradera antes de que la herramienta MCP responda. Stdout transporta únicamente tramas del protocolo MCP, mientras que los avisos, errores y diagnósticos de RUST_LOG (por defecto en warn) salen por stderr para que los capture el registro del cliente.',
					'Puedes pasar --app-data /path/to/app-data para cambiar el directorio de perfil del dispositivo al ejecutarlo sin interfaz gráfica o al probar aprobaciones separadas de plugins.',
				],
			},
			{
				id: 'kernel-and-plugin-tools',
				heading: 'Siete herramientas del núcleo más las de los plugins activos',
				paragraphs: [
					'El servidor MCP responde a initialize y registra siete herramientas del núcleo de inmediato, antes de que terminen de cargar los procesos de los plugins. Así la búsqueda, lectura, edición y consulta de enlaces funcionan enseguida, mientras que el primer listado completo de herramientas o la primera llamada a un plugin espera a que terminen de iniciar los plugins activos.',
					'Cada plugin activo también expone sus herramientas aprobadas bajo <plugin_id>.<tool_name>, como tasks.list o tasks.create, usando el JSON Schema del plugin y las capacidades aprobadas en ese dispositivo. Si un plugin declara un nombre que choca con una herramienta del núcleo, prevalece la del núcleo. Desactivar o desinstalar un plugin quita sus herramientas y envía notifications/tools/list_changed al cliente.',
					'Las cuatro consultas de lectura y enlaces (workspace.read, links.backlinks, links.outgoing y links.unlinked) exigen id o path; si no pasas ninguno o pasas ambos, devuelven id_or_path_required. Las actualizaciones mediante notes.update exigen expected_revision, el hash BLAKE3 que devolvió workspace.read, para evitar que se sobrescriban en silencio cambios hechos desde otro editor.',
				],
				table: {
					headers: ['Herramienta', 'Tipo', 'Qué hace'],
					rows: [
						[
							'workspace.search',
							'Herramienta del núcleo',
							'Busca notas y archivos como texto plano con coincidencia por prefijo; filtra por tipo, carpeta o etiqueta.',
						],
						[
							'workspace.read',
							'Herramienta del núcleo',
							'Lee una nota, tarea, proyecto o archivo Markdown por id o path, devolviendo propiedades, cuerpo y revision.',
						],
						[
							'notes.create',
							'Herramienta del núcleo',
							'Crea una nueva nota Markdown cuyo nombre de archivo proviene de title en la carpeta elegida.',
						],
						[
							'notes.update',
							'Herramienta del núcleo',
							'Actualiza título, cuerpo o propiedades (null elimina una clave) solo si expected_revision sigue coincidiendo.',
						],
						[
							'links.backlinks',
							'Herramienta del núcleo (solo lectura)',
							'Lista notas que enlazan a un archivo con el contexto alrededor o el nombre de la propiedad.',
						],
						[
							'links.outgoing',
							'Herramienta del núcleo (solo lectura)',
							'Lista los enlaces dentro de una nota en orden, incluidos los destinos sin resolver.',
						],
						[
							'links.unlinked',
							'Herramienta del núcleo (solo lectura)',
							'Lista hasta 200 notas que mencionan un título o alias sin enlazarlo, junto con un indicador complete.',
						],
						[
							'<plugin_id>.<tool_name>',
							'Herramienta de plugin',
							'Ejecuta acciones aprobadas de plugins como tasks.list o tasks.create según el JSON Schema de cada plugin.',
						],
					],
				},
			},
			{
				id: 'configure-claude-and-cursor',
				heading: 'Configura Claude Desktop, Cursor y las rutas del binario',
				paragraphs: [
					'Abre Ajustes > Herramientas externas dentro de Noura para copiar una configuración prellenada con la ruta de tu ejecutable instalado. Haz clic en Probar conexión para lanzar exactamente ese comando como lo haría un cliente MCP y verificar el nombre y la versión del servidor.',
					'En clientes como Claude Desktop o Cursor que leen un mapa JSON mcpServers, agrega la entrada noura que aparece abajo y reemplaza el argumento de carpeta por tu propia ruta. Verifica la ruta del ejecutable según tu sistema operativo para que el cliente encuentre el binario después de reiniciar.',
				],
				diagram: {
					src: '/blog/diagrams/mcp-config-es.webp',
					alt: 'Fragmento de configuración mcp.json para conectar Claude o Cursor a noura mcp junto a las rutas del binario para macOS, paquetes de Linux, AppImage y Windows',
					caption: 'Apunta mcpServers al binario instalado de Noura y a la ruta de tu carpeta de trabajo. En Linux con AppImage, señala el archivo .AppImage en sí y no el montaje temporal.',
					width: 1840,
					height: 800,
				},
				figure: {
					src: '/screens/tasks.webp',
					alt: 'Plugin Tareas de Noura mostrando tareas estructuradas respaldadas por archivos Markdown simples',
					caption:
						'Cuando Tareas está activo, los clientes MCP conectados pueden llamar a tasks.list y tasks.create sobre los mismos archivos Markdown que ves en la app de escritorio.',
					width: 2400,
					height: 1560,
				},
			},
			{
				id: 'ollama-and-byok-inside-noura',
				heading: 'Usa modelos locales de Ollama o claves BYOK dentro de Noura',
				paragraphs: [
					'También puedes mantener la IA dentro de la propia aplicación usando el chat de IA y los Orbs. Los espacios nuevos dejan el plugin Chat desactivado hasta que lo enciendes en Ajustes > Complementos > Chat y agregas un proveedor.',
					'Para inferencia sin conexión, despliega Local o personalizado en Ajustes > Complementos > Chat, elige Ollama o Compatible con OpenAI, deja Dirección en blanco para que Ollama use http://localhost:11434/v1/, escribe el nombre del modelo y haz clic en Guardar proveedor. Con Ollama, el contenido de tu espacio no sale de tu máquina.',
					'Para modelos en la nube, Noura incluye 303 proveedores con soporte de texto de models.dev, entre ellos OpenAI, Anthropic, Google Gemini y OpenRouter (además del inicio de sesión con ChatGPT Plus o Pro bajo OpenAI). Pega tu clave en Clave de API y haz clic en Guardar clave. Las claves se guardan en el gestor de credenciales de tu sistema operativo y nunca aparecen en archivos del espacio, índices SQLite, registros, instantáneas de sincronización ni plugins.',
				],
			},
			{
				id: 'safety-boundaries-and-errors',
				heading: 'Límites de seguridad antes de conectar un cliente externo',
				paragraphs: [
					'Conectar un cliente MCP externo permite que esa aplicación lea y edite de inmediato el espacio seleccionado, sin pedir confirmación en cada llamada desde Noura. Conecta solo clientes en los que confíes para esa carpeta y prueba configuraciones nuevas primero sobre una copia de tu espacio.',
					'Incluso con un cliente externo conectado, Noura mantiene límites estrictos en disco en cada llamada: bloquea el acceso a .noura, rechaza rutas de escape de directorio, impide enlaces simbólicos en destinos de escritura y protege nombres reservados como AGENTS.md.',
					'Las llamadas fallidas devuelven JSON con campos estables code y message, incluidos id_or_path_required, plugin_disabled, plugin_not_installed y tool_stopped si un worker se detiene antes de responder. Si prefieres confirmaciones por acción o rastreo de contaminación antes de que salgan datos de la carpeta, usa los Orbs dentro de Noura en modo Preguntar primero o Auto.',
				],
			},
		],
		takeaways: [
			'noura mcp y el binario independiente noura-mcp comparten los mismos servicios app-core que la app de escritorio y escriben en disco de forma duradera antes de responder por stdio.',
			'Siete herramientas del núcleo se registran al instante, con verificación BLAKE3 expected_revision en notes.update, más herramientas aprobadas de plugins como tasks.list.',
			'Los clientes MCP externos leen y editan sin avisos por llamada, pero Noura sigue bloqueando .noura, escapes de ruta, enlaces simbólicos en escrituras y AGENTS.md.',
		],
		relatedLinks: [
			{ label: 'Explorar servidor MCP', href: '/es/product/mcp/' },
			{ label: 'Guía de IA local', href: '/es/solutions/local-ai/' },
			{
				label: 'Ensayo sobre contexto interoperable',
				href: '/es/blog/interoperable-context-needs-more-than-local-notes/',
			},
		],
		faqs: [
			{
				question: '¿Cuál es la diferencia entre noura mcp y noura-mcp?',
				answer:
					'Ambos ejecutan exactamente la misma implementación de servidor MCP de crates/mcp-server sobre stdio para una sola carpeta de espacio. Usa noura mcp si ya tienes instalada la app de escritorio, o noura-mcp si prefieres un binario independiente sin el ejecutable de escritorio.',
			},
			{
				question:
					'¿Puede un cliente MCP sobrescribir en silencio cambios que hice en otro editor?',
				answer:
					'No. notes.update exige el hash BLAKE3 expected_revision que devuelve workspace.read. Si otra app o editor de texto guardó cambios antes, la actualización falla en lugar de pisar tu archivo.',
			},
			{
				question: '¿Noura me pide confirmación antes de cada llamada de herramienta MCP?',
				answer:
					'No. Una vez que configuras y lanzas un cliente MCP externo contra un espacio, ese cliente puede leer y modificar los archivos permitidos por el límite sin cuadros de confirmación por llamada. Conecta solo aplicaciones de confianza. Si quieres aprobaciones por acción, usa el chat de IA y los Orbs integrados en Noura en modo Preguntar primero o Auto.',
			},
			{
				question:
					'¿Dónde se guardan las claves de API cuando uso proveedores BYOK junto con Ollama local?',
				answer:
					'Las claves de API de proveedores como OpenAI, Anthropic, Google Gemini y OpenRouter permanecen en el gestor de credenciales de tu sistema operativo. Nunca se escriben en archivos del espacio, índices SQLite, registros, instantáneas de sincronización ni plugins. Ollama se conecta localmente en http://localhost:11434/v1/ sin necesidad de clave.',
			},
		],
	},
};
