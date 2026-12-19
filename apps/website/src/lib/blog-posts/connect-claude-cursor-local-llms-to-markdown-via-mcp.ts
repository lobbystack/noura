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
		lead: 'In our essay on interoperable context, we argued that local notes leave most of your work behind cloud APIs when tasks, calendars, and transcripts live elsewhere. This guide covers the setup: connect Claude Desktop, Cursor, or any MCP client to your Noura folder over local stdio, and run Ollama or your own API keys inside Noura without handing workspace data to a cloud connector.',
		heroVisual: {
			src: '/screens/ai.webp',
			alt: 'Noura AI interface working directly alongside plain Markdown files inside a local workspace',
			caption:
				'Noura exposes the same local Rust workspace services to its built-in AI chat, Orbs, and external MCP clients over stdio.',
			width: 2400,
			height: 1560,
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
				example: {
					beforeTitle: 'mcpServers JSON configuration',
					beforeCode: [
						'{',
						'  "mcpServers": {',
						'    "noura": {',
						'      "command": "/Applications/Noura.app/Contents/MacOS/noura",',
						'      "args": ["mcp", "--workspace", "/path/to/your_workspace"]',
						'    }',
						'  }',
						'}',
					].join('\n'),
					afterTitle: 'Binary path checks by platform',
					afterPoints: [
						'macOS: move Noura to /Applications first so macOS does not run it under a temporary AppTranslocation path.',
						'Linux package installs: use /usr/bin/noura as the command path.',
						'Linux AppImage: point command to the .AppImage file itself rather than the temporary /tmp/.mount_... directory.',
						'Windows: point command to your installed noura.exe path.',
					],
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
					'You can also keep AI inside Noura itself using AI chat and Orbs. New workspaces leave the AI plugin turned off until you toggle it on under Settings > Plugins > AI and add a provider.',
					'For offline inference, expand Local or custom under Settings > Plugins > AI, pick Ollama or OpenAI-compatible, leave Address blank for Ollama to use http://localhost:11434/v1/, enter the model name, and click Save provider. With Ollama, workspace content stays on your machine.',
					'For cloud models, Noura bundles 303 text-capable providers from models.dev, including OpenAI, Anthropic, Google Gemini, and OpenRouter (plus ChatGPT Plus or Pro sign-in under OpenAI). Paste your API key into API key and click Save key. Keys live in your operating system credential store and never appear in workspace files, SQLite indexes, logs, sync snapshots, or plugins.',
				],
			},
			{
				id: 'safety-boundaries-and-errors',
				heading: 'Safety limits before you connect an external client',
				paragraphs: [
					'Connecting an external MCP client lets that app read and edit your selected workspace immediately, with no per-call confirmation prompt from Noura. Connect only clients you trust with that folder, and test new setups against a copy of your workspace first if you want a margin of safety.',
					'Even with an external client connected, Noura still enforces disk boundaries on every call. It blocks access to .noura, rejects path traversal, refuses symlinks on mutation targets, and protects reserved filenames such as AGENTS.md.',
					'Failed calls return JSON with stable code and message fields, including id_or_path_required, plugin_disabled, plugin_not_installed, and tool_stopped if a worker exits before replying. If you prefer per-action approval prompts or taint tracking before data leaves the folder, run Orbs inside Noura instead using Ask or Auto mode.',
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
					'No. Once you configure and launch an external MCP client against a workspace, that client can read and modify files allowed by the boundary without per-call prompts. Only connect trusted apps. If you want approval dialogs, use Noura’s built-in AI chat and Orbs in Ask or Auto mode.',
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
		lead: 'Dans notre essai sur le contexte interopérable, nous expliquions pourquoi des notes locales ne suffisent pas tant que tâches, calendrier et transcriptions restent derrière des API infonuagiques. Ce guide couvre la mise en place : relier Claude Desktop, Cursor ou tout client MCP à votre dossier Noura en stdio local, et utiliser Ollama ou vos propres clés API dans Noura sans connecteur externe.',
		heroVisual: {
			src: '/screens/ai.webp',
			alt: 'Interface IA de Noura travaillant directement sur des fichiers Markdown dans un dossier local',
			caption:
				'Noura expose les mêmes services Rust locaux à son chat IA, à ses Orbs et aux clients MCP externes via stdio.',
			width: 2400,
			height: 1560,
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
					'Ouvrez Réglages > External tools dans Noura pour copier une configuration préremplie avec votre exécutable installé. Lancez ensuite Tester la connexion : Noura exécute la commande exacte comme un client MCP et affiche le nom et la version du serveur.',
					'Pour les clients comme Claude Desktop ou Cursor qui lisent un objet JSON mcpServers, ajoutez l’entrée noura ci-dessous et remplacez le chemin du dossier de travail. Vérifiez le chemin du binaire pour votre système afin qu’il reste valide après un redémarrage.',
				],
				example: {
					beforeTitle: 'Configuration JSON mcpServers',
					beforeCode: [
						'{',
						'  "mcpServers": {',
						'    "noura": {',
						'      "command": "/Applications/Noura.app/Contents/MacOS/noura",',
						'      "args": ["mcp", "--workspace", "/path/to/your_workspace"]',
						'    }',
						'  }',
						'}',
					].join('\n'),
					afterTitle: 'Chemin d’exécutable selon le système',
					afterPoints: [
						'macOS : déplacez Noura dans /Applications avant de le configurer afin d’éviter un chemin temporaire AppTranslocation.',
						'Linux (paquet installé) : indiquez /usr/bin/noura.',
						'Linux (AppImage) : pointez vers le fichier .AppImage lui-même plutôt que vers le dossier temporaire /tmp/.mount_... créé au lancement.',
						'Windows : indiquez le chemin vers votre exécutable noura.exe installé.',
					],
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
					'Vous pouvez aussi garder l’IA directement dans Noura via le chat et les Orbs. Les nouveaux espaces laissent l’extension IA désactivée jusqu’à ce que vous l’activiez dans Réglages > Extensions > IA et ajoutiez un fournisseur.',
					'Pour une inférence hors ligne, ouvrez Local or custom dans Réglages > Extensions > IA, choisissez Ollama ou OpenAI-compatible, laissez Address vide pour pointer vers http://localhost:11434/v1/, saisissez le nom du modèle et cliquez sur Enregistrer le fournisseur. Avec Ollama, le contenu de votre espace ne quitte pas votre ordinateur.',
					'Pour les modèles hébergés, Noura inclut 303 fournisseurs texte issus de models.dev, dont OpenAI, Anthropic, Google Gemini et OpenRouter (ainsi que la connexion ChatGPT Plus ou Pro sous OpenAI). Collez votre clé dans API key et cliquez sur Enregistrer la clé. Les clés restent dans le gestionnaire d’identifiants du système et ne sont jamais écrites dans vos fichiers, l’index SQLite, les journaux, la synchronisation ou les extensions.',
				],
			},
			{
				id: 'safety-boundaries-and-errors',
				heading: 'Limites de sécurité avant de connecter un client externe',
				paragraphs: [
					'Connecter un client MCP externe donne à cette application le droit immédiat de lire et de modifier l’espace choisi, sans demande de confirmation par appel. Ne connectez que des clients de confiance, et faites un essai sur une copie de votre dossier si vous découvrez un nouvel outil.',
					'Même avec un client externe, Noura maintient ses garde-fous sur chaque opération disque. Il bloque l’accès à .noura, refuse toute traversée de répertoire, rejette les liens symboliques sur les cibles modifiées et protège les noms réservés comme AGENTS.md.',
					'Les erreurs reviennent en JSON avec les champs stables code et message, dont id_or_path_required, plugin_disabled, plugin_not_installed et tool_stopped si un processus s’arrête avant de répondre. Si vous voulez des confirmations action par action ou le suivi de contamination avant qu’une donnée ne sorte du dossier, passez par les Orbs intégrés à Noura en mode Ask ou Auto.',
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
					'Non. Une fois un client MCP externe configuré sur un espace, il lit et modifie les fichiers autorisés sans dialogue de validation à chaque appel. Ne connectez que des applications fiables. Pour des demandes de validation par action, utilisez le chat IA et les Orbs dans Noura en mode Ask ou Auto.',
			},
			{
				question:
					'Où sont stockées les clés API lorsque j’utilise des fournisseurs BYOK avec Ollama ?',
				answer:
					'Les clés API de fournisseurs comme OpenAI, Anthropic, Google Gemini et OpenRouter restent dans le gestionnaire d’identifiants du système d’exploitation. Elles n’entrent jamais dans vos fichiers de travail, l’index SQLite, les journaux, les instantanés de synchronisation ou les extensions. Ollama tourne en local sur http://localhost:11434/v1/ sans clé.',
			},
		],
	},
};
