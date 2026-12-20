import type { Locale } from '$lib/i18n';
import { post as bestJoplinAlternativesPost } from './blog-posts/best-joplin-alternatives';
import { post as bestLogseqAlternativesPost } from './blog-posts/best-logseq-alternatives';
import { post as bestNotionAlternativesPost } from './blog-posts/best-notion-alternatives';
import { post as bestObsidianAlternativesPost } from './blog-posts/best-obsidian-alternatives';
import { post as bestTriliumAlternativesPost } from './blog-posts/best-trilium-notes-alternatives';
import { post as mcpPost } from './blog-posts/connect-claude-cursor-local-llms-to-markdown-via-mcp';
import { post as meetingTranscriptionPost } from './blog-posts/free-offline-meeting-transcription-macos-windows-linux';
import { post as notionVsTriliumPost } from './blog-posts/notion-vs-trilium';
import { post as nouraVsJoplinPost } from './blog-posts/noura-vs-joplin';
import { post as nouraVsLogseqPost } from './blog-posts/noura-vs-logseq';
import { post as nouraVsTriliumPost } from './blog-posts/noura-vs-trilium';
import { post as obsidianVsTriliumPost } from './blog-posts/obsidian-vs-trilium';
import { post as rustRewritePost } from './blog-posts/rewriting-from-typescript-and-tauri-to-rust-and-egui';
import { post as ruleOfTwoPost } from './blog-posts/sandboxing-ai-agents-with-the-rule-of-two';
import { post as selfHostSyncPost } from './blog-posts/self-host-end-to-end-encrypted-markdown-sync';
import { post as sqliteCachePost } from './blog-posts/sqlite-is-a-disposable-cache-not-our-database';
import { post as teamCostsPost } from './blog-posts/what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026';
import { post as wasmPluginPost } from './blog-posts/why-every-feature-is-a-webassembly-plugin';

export const blogSlugs = [
	'obsidian-vs-trilium',
	'notion-vs-trilium',
	'noura-vs-trilium',
	'noura-vs-joplin',
	'noura-vs-logseq',
	'best-notion-alternatives',
	'best-obsidian-alternatives',
	'best-joplin-alternatives',
	'best-logseq-alternatives',
	'best-trilium-notes-alternatives',
	'interoperable-context-needs-more-than-local-notes',
	'connect-claude-cursor-local-llms-to-markdown-via-mcp',
	'why-every-feature-is-a-webassembly-plugin',
	'rewriting-from-typescript-and-tauri-to-rust-and-egui',
	'sqlite-is-a-disposable-cache-not-our-database',
	'sandboxing-ai-agents-with-the-rule-of-two',
	'free-offline-meeting-transcription-macos-windows-linux',
	'self-host-end-to-end-encrypted-markdown-sync',
	'what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026',
	'noura-vs-obsidian',
	'noura-vs-notion',
	'noura-vs-clickup',
	'noura-for-linux',
] as const;
export type BlogSlug = (typeof blogSlugs)[number];

export interface BlogComparisonExample {
	beforeTitle: string;
	beforeCode: string;
	afterTitle: string;
	afterPoints: ReadonlyArray<string>;
}

export interface BlogFigure {
	src: string;
	alt: string;
	caption: string;
	width: number;
	height: number;
}

export interface BlogTable {
	headers: ReadonlyArray<string>;
	rows: ReadonlyArray<ReadonlyArray<string>>;
}

export interface BlogSection {
	id: string;
	heading: string;
	paragraphs: ReadonlyArray<string>;
	bullets?: ReadonlyArray<string>;
	example?: BlogComparisonExample;
	figure?: BlogFigure;
	table?: BlogTable;
}

export interface BlogFaqItem {
	question: string;
	answer: string;
}

export interface BlogPost {
	slug: BlogSlug;
	title: string;
	metaTitle: string;
	description: string;
	category: string;
	publishedAt: string;
	updatedAt: string;
	publishedLabel: string;
	readingTime: string;
	author: string;
	lead: string;
	heroVisual: BlogFigure;
	sections: ReadonlyArray<BlogSection>;
	takeaways?: ReadonlyArray<string>;
	relatedLinks?: ReadonlyArray<{ label: string; href: string }>;
	faqs: ReadonlyArray<BlogFaqItem>;
}

export interface BlogIndexCopy {
	title: string;
	description: string;
	heading: [string, string];
	intro: string;
	readArticle: string;
	ctaHeading: [string, string];
	ctaBody: string;
	ctaDownload: string;
	ctaPricing: string;
}

export const blogIndexCopy: Record<Locale, BlogIndexCopy> = {
	en: {
		title: 'Blog | Noura',
		description:
			'Product comparisons, local-first architecture notes, and workflow guides from the Noura team.',
		heading: ['Notes from building', 'an open workspace.'],
		intro:
			'Architecture notes, honest tool comparisons, and essays on owning your files.',
		readArticle: 'Read article',
		ctaHeading: ['Start with a folder.', 'Own your workflow.'],
		ctaBody:
			'Download Noura free for macOS, Windows, or Linux. No account required.',
		ctaDownload: 'Download Noura',
		ctaPricing: 'See sync plans',
	},
	fr: {
		title: 'Blogue | Noura',
		description:
			'Comparatifs de produits, notes d’architecture locale et guides de travail de l’équipe Noura.',
		heading: ['Carnets de bord', 'd’un espace ouvert.'],
		intro:
			'Notes d’architecture, comparatifs honnêtes et essais sur la maîtrise de vos fichiers.',
		readArticle: 'Lire l’article',
		ctaHeading: ['Commencez par un dossier.', 'Gardez vos fichiers.'],
		ctaBody:
			'Téléchargez Noura gratuitement sur macOS, Windows ou Linux. Aucun compte requis en local.',
		ctaDownload: 'Télécharger Noura',
		ctaPricing: 'Voir les tarifs',
	},
};

export const blogPosts: Record<BlogSlug, Record<Locale, BlogPost>> = {
	'obsidian-vs-trilium': obsidianVsTriliumPost,
	'notion-vs-trilium': notionVsTriliumPost,
	'noura-vs-trilium': nouraVsTriliumPost,
	'noura-vs-joplin': nouraVsJoplinPost,
	'noura-vs-logseq': nouraVsLogseqPost,
	'best-notion-alternatives': bestNotionAlternativesPost,
	'best-obsidian-alternatives': bestObsidianAlternativesPost,
	'best-joplin-alternatives': bestJoplinAlternativesPost,
	'best-logseq-alternatives': bestLogseqAlternativesPost,
	'best-trilium-notes-alternatives': bestTriliumAlternativesPost,
	'interoperable-context-needs-more-than-local-notes': {
		en: {
			slug: 'interoperable-context-needs-more-than-local-notes',
			title: 'Interoperable context needs more than local notes',
			metaTitle: 'Interoperable context needs more than local notes | Noura',
			description:
				'OpenAI, Notion, Microsoft, and NVIDIA called for interoperable context, and Obsidian pushed back with local files. Your whole workspace belongs in one folder.',
			category: 'Opinion',
			publishedAt: '2026-12-19',
			updatedAt: '2026-12-19',
			publishedLabel: 'December 19, 2026',
			readingTime: '5 min read',
			author: 'Noura Team',
			lead: 'Two open letters titled Interoperable Context landed a day apart in December 2026. On December 7, OpenAI, Notion, Microsoft, and NVIDIA called for portable context across AI tools. On December 8, Obsidian CEO Steph Ango published interoperable.md to argue that APIs between third-party clouds are permissioned access, and that real interoperability lives in files on your drive. We agree with interoperable.md, and we think the argument has to cover the rest of your workspace too.',
			heroVisual: {
				src: '/screens/ai.webp',
				alt: 'Noura AI chat and Orbs working directly on plain Markdown files inside a local workspace folder',
				caption:
					'In Noura, AI chat, Orbs, notes, tasks, and calendar all read and write plain Markdown files in one folder on your computer.',
				width: 2400,
				height: 1560,
			},
			sections: [
				{
					id: 'the-catch-in-the-first-letter',
					heading: 'The catch inside the first letter',
					paragraphs: [
						'Early in interoperable-context.org, the authors define what context means for an AI agent: "our habits and preferences, the sources we trust, how we work, what a good email looks like".',
						'Two paragraphs later, the letter carves out an exception: "Not all data needs to be interoperable: users and platforms may reasonably expect conversation histories, memories, personalization, and other internal states to be kept private within an agent or host platform, and providers may need to protect proprietary model and system information."',
						'Read those two passages side by side. Standards like MCP and AGENTS.md let agents pass documents and instructions between apps, while the accumulated memory of how you actually work stays fenced inside each host platform.',
						'Steph Ango put the problem in plain terms on December 8 at interoperable.md: "When your data is stored by a third party, connecting two apps through a proprietary API is not interoperability. It\'s permissioned access."',
						'When your work sits on a vendor server, moving it depends on an active login, an approved integration, and terms of service that can change whenever the vendor wants. Real interoperability already exists on your disk in plain text, Markdown, JSON, CSV, and SQLite. Any local tool or agent can read a folder offline without an account or an API key.',
					],
				},
				{
					id: 'notes-alone-are-not-enough',
					heading: 'Local notes solve only part of the problem',
					paragraphs: [
						'That response is right, and it stops too early.',
						'Most people who keep their notes in local Markdown still run the rest of their life or company across separate cloud tools. Tasks live in one app, calendar lives in another, and project boards, meeting transcripts, voice notes, and AI chat histories each sit in their own service. Look at the supporter list on interoperable-context.org: cloud drives, task trackers, dictation apps, meeting recorders, and team wikis all promising to connect over APIs.',
						'When only your notes sit on disk, an AI agent looking at your folder sees a slice of your work. To see what is due today, turn a meeting transcript into tasks, check your week, or recall what you discussed with an agent yesterday, you are back to gluing together OAuth tokens and cloud connectors across five services. Your notes are local, while the rest of your context stays behind permissioned APIs.',
					],
					example: {
						beforeTitle: 'Local notes beside five cloud silos',
						beforeCode: [
							'Notes: local Markdown folder',
							'Tasks: cloud task tracker behind OAuth',
							'Calendar: hosted calendar API',
							'Meetings: cloud recorder and transcript silo',
							'AI chats and memory: locked inside each chat host',
						].join('\n'),
						afterTitle: 'One Markdown folder for the whole workspace',
						afterPoints: [
							'Notes, tasks, projects, calendar, and transcripts stay as plain Markdown files on disk.',
							'AI chat history and Orb memory live in the same folder instead of a host cloud.',
							'Any local tool, script, or agent can read and update the folder offline with no API key.',
						],
					},
				},
				{
					id: 'whole-workspace-in-one-folder',
					heading: 'Putting the whole workspace in one folder',
					paragraphs: [
						'That gap is why we are making Noura. Noura is an open-source, MIT-licensed desktop workspace where everything stays as ordinary Markdown and plain files inside one folder on your computer. Open any folder and start writing notes in the Markdown editor right away.',
						'Beyond files, search, and the editor, everything in Noura is a WebAssembly plugin you can turn on per folder. Six built-in plugins ship today: Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI (chat and Orbs). Anyone can write new plugins with the SDK, or have an Orb help build one, for whatever else a personal setup or company needs.',
						'Every plugin stores its durable state as plain Markdown in the same folder. Delete Noura\'s local SQLite search index at any time, and Noura rebuilds the same state from your files. Because AI models read and write Markdown reliably, keeping all of your work in one local Markdown folder changes how agents operate:',
					],
					bullets: [
						'Noura AI chat and Orbs can read a meeting transcript, create and assign tasks, update project docs, and save memory right inside the folder.',
						'External agents like Claude or Cursor can work on the same workspace through noura mcp or by reading the folder directly on disk, offline and without a vendor API.',
						'Your AI chat history and saved memory live as files in your folder too, instead of staying locked inside a host platform.',
					],
					figure: {
						src: '/screens/files.webp',
						alt: 'Noura desktop app showing a plain Markdown workspace folder beside an open note',
						caption:
							'Every note, task, project brief, calendar entry, transcript, and AI chat lives as an ordinary file inside one folder you own.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'sync-and-open-source',
					heading: 'Sync and open source have to hold up too',
					paragraphs: [
						'There is one honest reason people keep drifting back to cloud platforms: they want their workspace on more than one device and shared with teammates.',
						'Local ownership should hold up when you turn sync on. In Noura, sync is optional and end-to-end encrypted before bytes leave your device. Both the desktop app and the sync server are open source under the MIT license, so you can work offline forever with no account, self-host the sync server on SQLite or PostgreSQL, or use hosted encrypted sync.',
						'We also want to be upfront about where Noura is today: native Rust desktop builds ship now for macOS, Windows, and Linux in 0.6.0, while mobile apps are still ahead on the roadmap.',
					],
				},
				{
					id: 'own-the-folder',
					heading: 'Own the whole folder',
					paragraphs: [
						'You should be able to copy your personal second brain or company workspace to an external drive, commit it to Git, open any file in another editor ten years from now, or point a new AI model at the whole folder tomorrow without asking a platform for permission.',
						'Download Noura free for macOS, Windows, or Linux at noura.app, open a folder on your computer, and keep your notes, tasks, calendar, transcripts, and AI context in one place you own.',
					],
				},
			],
			takeaways: [
				'The December 7 Interoperable Context letter leaves conversation histories, memories, and personalization inside each host platform.',
				'Keeping notes in local Markdown helps, yet tasks, calendars, transcripts, and AI chats stay trapped in cloud silos when they live in separate apps.',
				'Noura puts notes, tasks, projects, calendar, meeting transcripts, and AI inside one local Markdown folder under the MIT license, with optional end-to-end encrypted sync.',
			],
			relatedLinks: [
				{ label: 'Explore AI and Orbs', href: '/product/ai/' },
				{ label: 'Explore Tasks', href: '/product/tasks/' },
				{ label: 'See sync plans', href: '/pricing/' },
			],
			faqs: [
				{
					question:
						'What is the difference between interoperable-context.org and interoperable.md?',
					answer:
						'The December 7, 2026 letter at interoperable-context.org calls for shared protocols like MCP and AGENTS.md while carving out conversation histories, memories, and personalization as private to each host platform. The December 8 response at interoperable.md argues that APIs over vendor-held data are permissioned access, and that real interoperability relies on local open files you own.',
				},
				{
					question: 'Can external AI agents work directly on a Noura workspace?',
					answer:
						'Yes. External tools can connect through noura mcp over the same Rust services Noura uses, or read and edit the plain Markdown files directly in your folder offline without cloud API keys or logins.',
				},
				{
					question: 'Where does Noura store tasks, calendar entries, and AI chats?',
					answer:
						'Every plugin stores its durable state as plain Markdown and ordinary files inside your workspace folder. The local SQLite search index is disposable and rebuilds from disk if deleted.',
				},
				{
					question: 'Does Noura require cloud sync or an account?',
					answer:
						'No. The MIT desktop app works offline forever with no account. Optional end-to-end encrypted sync is available through hosted plans starting with a free 100 MB tier, or by self-hosting the MIT sync server on SQLite or PostgreSQL.',
				},
			],
		},
		fr: {
			slug: 'interoperable-context-needs-more-than-local-notes',
			title: 'Un contexte interopérable demande plus que des notes locales',
			metaTitle: 'Un contexte interopérable demande plus que des notes | Noura',
			description:
				'OpenAI, Notion, Microsoft et NVIDIA prônent un contexte interopérable, et Obsidian répond par des fichiers locaux. Tout votre espace mérite un seul dossier.',
			category: 'Opinion',
			publishedAt: '2026-12-19',
			updatedAt: '2026-12-19',
			publishedLabel: '19 décembre 2026',
			readingTime: '5 min de lecture',
			author: 'L’équipe Noura',
			lead: 'Deux lettres ouvertes intitulées Interoperable Context sont parues à un jour d’intervalle en décembre 2026. Le 7 décembre, OpenAI, Notion, Microsoft et NVIDIA ont appelé à rendre le contexte portable entre outils d’IA. Le 8 décembre, le PDG d’Obsidian, Steph Ango, a publié interoperable.md pour rappeler que des API entre nuages tiers restent un accès soumis à permission, et que la vraie interopérabilité passe par des fichiers sur votre disque. Nous sommes d’accord avec interoperable.md, et nous pensons que ce principe doit couvrir tout le reste de votre espace de travail.',
			heroVisual: {
				src: '/screens/ai.webp',
				alt: 'Le chat IA et les Orbs de Noura travaillant directement sur des fichiers Markdown dans un dossier local',
				caption:
					'Dans Noura, le chat IA, les Orbs, les notes, les tâches et le calendrier lisent et écrivent tous des fichiers Markdown ordinaires dans un seul dossier.',
				width: 2400,
				height: 1560,
			},
			sections: [
				{
					id: 'the-catch-in-the-first-letter',
					heading: 'La réserve cachée dans la première lettre',
					paragraphs: [
						'Au début d’interoperable-context.org, les auteurs définissent le contexte d’un agent IA : « nos habitudes et nos préférences, les sources auxquelles nous faisons confiance, notre façon de travailler, ce à quoi ressemble un bon courriel ».',
						'Deux paragraphes plus loin, la lettre ajoute une exception : « Toutes les données n’ont pas besoin d’être interopérables : les utilisateurs et les plateformes peuvent raisonnablement s’attendre à ce que les historiques de conversation, les mémoires, la personnalisation et d’autres états internes restent privés au sein d’un agent ou d’une plateforme hôte, et les fournisseurs peuvent devoir protéger les informations propriétaires de leurs modèles et de leurs systèmes. »',
						'Lisez ces deux passages côte à côte. Des normes comme MCP et AGENTS.md permettent aux agents de s’échanger des documents et des consignes, pendant que la mémoire accumulée sur votre façon de travailler reste enfermée dans chaque plateforme hôte.',
						'Le 8 décembre, Steph Ango a résumé le problème sur interoperable.md : « Lorsque vos données sont stockées par un tiers, relier deux applications par une API propriétaire n’est pas de l’interopérabilité. C’est un accès soumis à permission. »',
						'Tant que votre travail repose sur le serveur d’un fournisseur, le déplacer dépend d’une session active, d’une intégration autorisée et de conditions d’utilisation modifiables à tout moment. La vraie interopérabilité existe déjà sur votre disque en texte brut, Markdown, JSON, CSV et SQLite. N’importe quel outil ou agent local peut lire un dossier hors ligne, sans compte ni clé API.',
					],
				},
				{
					id: 'notes-alone-are-not-enough',
					heading: 'Les notes locales ne règlent qu’une partie du problème',
					paragraphs: [
						'Cette réponse vise juste, mais s’arrête trop tôt.',
						'La plupart des personnes qui gardent leurs notes en Markdown local gèrent encore le reste de leur vie ou de leur entreprise dans des services infonuagiques séparés. Les tâches sont dans une application, le calendrier dans une autre, et les tableaux de projet, transcriptions de réunions, notes vocales et historiques de chat IA restent éparpillés ailleurs. Regardez les signataires d’interoperable-context.org : disques en ligne, gestionnaires de tâches, outils de dictée, enregistreurs de réunions et wikis d’équipe qui promettent tous de se parler par API.',
						'Quand seules vos notes sont sur votre disque, un agent IA qui lit votre dossier ne voit qu’une fraction de votre travail. Pour consulter ce qui arrive à échéance aujourd’hui, transformer une transcription de réunion en tâches, vérifier votre semaine ou retrouver ce que vous avez dit à un agent la veille, il faut encore relier des jetons OAuth et des connecteurs entre cinq services. Vos notes sont locales, pendant que le reste de votre contexte demeure derrière des API soumises à permission.',
					],
					example: {
						beforeTitle: 'Notes locales à côté de cinq silos en ligne',
						beforeCode: [
							'Notes : dossier Markdown local',
							'Tâches : outil en ligne derrière OAuth',
							'Calendrier : API d’agenda hébergée',
							'Réunions : enregistreur et transcriptions dans le nuage',
							'Chats et mémoire IA : enfermés dans chaque service de chat',
						].join('\n'),
						afterTitle: 'Un seul dossier Markdown pour tout l’espace',
						afterPoints: [
							'Notes, tâches, projets, calendrier et transcriptions restent en fichiers Markdown sur disque.',
							'L’historique de chat IA et la mémoire des Orbs vivent dans le même dossier.',
							'N’importe quel outil, script ou agent local lit et modifie le dossier hors ligne sans clé API.',
						],
					},
				},
				{
					id: 'whole-workspace-in-one-folder',
					heading: 'Réunir tout l’espace de travail dans un seul dossier',
					paragraphs: [
						'C’est pour combler cet écart que nous faisons Noura. Noura est un espace de travail de bureau libre sous licence MIT où tout reste sous forme de fichiers Markdown et de fichiers ordinaires dans un seul dossier sur votre ordinateur. Ouvrez n’importe quel dossier et commencez tout de suite à écrire dans l’éditeur Markdown.',
						'Au-delà des fichiers, de la recherche et de l’éditeur, tout dans Noura fonctionne sous forme d’extensions WebAssembly activables dossier par dossier. Six extensions intégrées sont incluses aujourd’hui : Tâches, Projets, Calendrier, Dictée, Transcription de réunions et IA (chat et Orbs). N’importe qui peut en créer d’autres avec le SDK, ou demander à un Orb d’aider à en bâtir une selon ses besoins personnels ou ceux de son entreprise.',
						'Chaque extension enregistre son état durable en Markdown ordinaire dans le même dossier. Supprimez l’index de recherche SQLite local à tout moment : Noura reconstruit exactement le même état à partir de vos fichiers. Comme les modèles d’IA lisent et écrivent très bien le Markdown, regrouper tout votre travail dans un seul dossier change concrètement ce que les agents peuvent faire :',
					],
					bullets: [
						'Le chat IA et les Orbs de Noura lisent une transcription de réunion, créent et assignent des tâches, mettent à jour la documentation et enregistrent de la mémoire dans le dossier.',
						'Des agents externes comme Claude ou Cursor travaillent sur le même espace via noura mcp ou en lisant directement le dossier sur disque, hors ligne et sans API propriétaire.',
						'Votre historique de chat IA et votre mémoire enregistrée restent aussi sous forme de fichiers dans votre dossier, au lieu de rester enfermés dans une plateforme hôte.',
					],
					figure: {
						src: '/screens/files.webp',
						alt: 'L’application Noura affichant un dossier de fichiers Markdown à côté d’une note ouverte',
						caption:
							'Chaque note, tâche, fiche de projet, entrée de calendrier, transcription et conversation IA vit comme un fichier ordinaire dans un seul dossier à vous.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'sync-and-open-source',
					heading: 'La synchronisation et le code libre doivent suivre',
					paragraphs: [
						'Une bonne raison pousse encore beaucoup de gens vers le nuage : ils veulent retrouver leur espace sur plusieurs appareils et le partager avec leur équipe.',
						'La maîtrise locale doit tenir même quand on active la synchronisation. Dans Noura, la synchronisation reste optionnelle et chiffrée de bout en bout avant qu’un seul octet ne quitte votre appareil. L’application de bureau et le serveur de synchronisation sont tous deux libres sous licence MIT : vous pouvez travailler hors ligne pour toujours sans compte, auto-héberger le serveur sur SQLite ou PostgreSQL, ou choisir la synchronisation hébergée chiffrée.',
						'Nous tenons aussi à rester transparents sur l’avancement actuel : les versions de bureau natives en Rust sont offertes dès maintenant sur macOS, Windows et Linux en 0.6.0, et les applications mobiles suivent sur la feuille de route.',
					],
				},
				{
					id: 'own-the-folder',
					heading: 'Possédez le dossier entier',
					paragraphs: [
						'Vous devriez pouvoir copier votre deuxième cerveau personnel ou l’espace de votre entreprise sur un disque externe, le suivre dans Git, ouvrir chaque fichier dans un autre éditeur dans dix ans, ou pointer un nouveau modèle d’IA vers tout le dossier demain sans demander la permission à une plateforme.',
						'Téléchargez Noura gratuitement pour macOS, Windows ou Linux sur noura.app, ouvrez un dossier sur votre ordinateur et gardez vos notes, tâches, calendrier, transcriptions et contexte IA au même endroit.',
					],
				},
			],
			takeaways: [
				'La lettre Interoperable Context du 7 décembre garde les historiques de conversation, les mémoires et la personnalisation enfermés dans chaque plateforme hôte.',
				'Garder ses notes en Markdown local aide déjà, mais les tâches, le calendrier, les transcriptions et les chats IA restent en silos tant qu’ils vivent dans des applications séparées.',
				'Noura rassemble notes, tâches, projets, calendrier, transcriptions et IA dans un seul dossier Markdown sous licence MIT, avec synchronisation chiffrée de bout en bout en option.',
			],
			relatedLinks: [
				{ label: 'Découvrir l’IA et les Orbs', href: '/fr/product/ai/' },
				{ label: 'Découvrir Tâches', href: '/fr/product/tasks/' },
				{ label: 'Voir les tarifs', href: '/fr/pricing/' },
			],
			faqs: [
				{
					question:
						'Quelle est la différence entre interoperable-context.org et interoperable.md ?',
					answer:
						'La lettre du 7 décembre 2026 sur interoperable-context.org met de l’avant des protocoles partagés comme MCP et AGENTS.md tout en réservant à chaque plateforme hôte les historiques de conversation, mémoires et paramètres personnels. La réponse du 8 décembre sur interoperable.md soutient que des API sur des données hébergées par un tiers restent un accès soumis à permission, et que la vraie interopérabilité repose sur des fichiers locaux ouverts.',
				},
				{
					question:
						'Des agents IA externes peuvent-ils travailler directement sur un espace Noura ?',
					answer:
						'Oui. Des outils externes peuvent se connecter via noura mcp sur les mêmes services Rust que Noura, ou lire et modifier directement les fichiers Markdown du dossier hors ligne, sans clé API ni session infonuagique.',
				},
				{
					question:
						'Où Noura range-t-il les tâches, les événements de calendrier et les chats IA ?',
					answer:
						'Chaque extension stocke son état durable en Markdown et en fichiers ordinaires dans le dossier de votre espace. L’index de recherche SQLite local est jetable et se reconstruit depuis le disque s’il est supprimé.',
				},
				{
					question: 'Faut-il un compte ou une synchronisation en ligne pour utiliser Noura ?',
					answer:
						'Non. L’application de bureau sous licence MIT fonctionne hors ligne sans compte. Une synchronisation chiffrée de bout en bout optionnelle est offerte à partir d’un forfait Gratuit de 100 Mo, ou en auto-hébergeant le serveur MIT sur SQLite ou PostgreSQL.',
				},
			],
		},
	},
	'connect-claude-cursor-local-llms-to-markdown-via-mcp': mcpPost,
	'why-every-feature-is-a-webassembly-plugin': wasmPluginPost,
	'rewriting-from-typescript-and-tauri-to-rust-and-egui': rustRewritePost,
	'sqlite-is-a-disposable-cache-not-our-database': sqliteCachePost,
	'sandboxing-ai-agents-with-the-rule-of-two': ruleOfTwoPost,
	'free-offline-meeting-transcription-macos-windows-linux':
		meetingTranscriptionPost,
	'self-host-end-to-end-encrypted-markdown-sync': selfHostSyncPost,
	'what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026': teamCostsPost,
	'noura-vs-obsidian': {
		en: {
			slug: 'noura-vs-obsidian',
			title:
				'Noura vs. Obsidian: Native Tasks and Calendar on Plain Markdown Files',
			metaTitle: 'Noura vs. Obsidian: Native Tasks & Calendar on Markdown',
			description:
				'Compare Noura and Obsidian on native Tasks and Calendar, Rust speed, plain Markdown files, MIT licensing, and free or self-hosted encrypted sync.',
			category: 'Comparison',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: 'December 7, 2026',
			readingTime: '8 min read',
			author: 'Noura Team',
			lead: 'Obsidian proved local Markdown files beat cloud databases, yet managing tasks and schedules inside it still feels bolted on. Noura keeps your plain Markdown folder and gives you native Rust Tasks, Calendar, Projects, and MIT sync on day one.',
			heroVisual: {
				src: '/screens/tasks.webp',
				alt: 'Noura desktop app displaying the native Tasks plugin view beside Markdown workspace folders',
				caption:
					'Noura Tasks runs as a built-in WebAssembly plugin with its own native desktop interface, filters, and due dates backed by plain files in your folder.',
				width: 2400,
				height: 1560,
			},
			sections: [
				{
					id: 'stronger-defaults',
					heading:
						'Obsidian makes you assemble tasks and calendars out of plugins and syntax',
					paragraphs: [
						'Obsidian is an exceptional Markdown note editor and personal wiki. Friction arrives the moment people try to run their daily tasks, weekly calendar, and active projects inside the same vault.',
						'Because Obsidian treats note documents as its primary canvas, adding real task management or scheduling means hunting down community plugins like Tasks, Dataview, Full Calendar, Kanban, and Periodic Notes. Each plugin comes with its own maintainer, release schedule, settings panel, and CSS quirks.',
						'Worse, storing task state inside note text forces awkward inline conventions. You end up memorizing emoji markers for due dates, priorities, and recurrence rules, then wrapping Dataview or Tasks query code blocks inside Markdown files just to see what is due today.',
					],
					example: {
						beforeTitle: 'Typical Obsidian community plugin task syntax',
						beforeCode: [
							'- [ ] Draft Q1 roadmap 📅 2026-12-14 ⏫ 🔁 every week',
							'- [ ] Review API pull requests 📅 2026-12-09 🔼',
							'',
							'```tasks',
							'not done',
							'due before 2026-12-16',
							'sort by priority',
							'```',
						].join('\n'),
						afterTitle: 'How Noura handles the same workflow out of the box',
						afterPoints: [
							'Toggle Tasks, Calendar, and Projects on per folder with zero third-party setup.',
							'Click due dates, priorities, filters, and Kanban columns directly inside native desktop views.',
							'Read and edit every underlying record as clean Markdown and frontmatter in your folder.',
						],
					},
				},
				{
					id: 'native-plugins',
					heading:
						'Why Noura’s core-plus-plugin architecture changes what a plugin can be',
					paragraphs: [
						'In Noura, plugins are not bolted onto the side of a note editor. The Rust core itself is intentionally small: it owns local files, the WYSIWYG Markdown editor, instant full-text search, and the local speech kernel. Everything else, including Tasks, Projects, Calendar, AI chat, Dictation, and Meeting Transcription, is a WebAssembly plugin.',
						'Both first-party and third-party plugins run inside Wasmtime on the exact same capability boundary and render through Noura’s native desktop widget kit. That design unlocks far richer surfaces than patching Markdown text inside a note pane.',
						'As a result, Noura’s built-in Tasks, Calendar, and Projects views look and behave like dedicated productivity apps right out of the box. You get interactive month, week, and day calendar grids, structured project boards, filtered task views, and one-click links back to your notes without sacrificing modularity. If a folder only needs Markdown notes, switch those plugins off for that folder.',
					],
					figure: {
						src: '/screens/calendar.webp',
						alt: 'Noura desktop app showing the native Calendar plugin grid linked to workspace files',
						caption:
							'Noura Calendar renders a full desktop schedule view as a first-party WebAssembly plugin while reading and writing ordinary workspace files.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'markdown-files',
					heading:
						'You still keep every advantage of plain Markdown files',
					paragraphs: [
						'Choosing stronger defaults never means going back to a proprietary cloud database. Noura stores your notes, tasks, project briefs, calendar records, and transcripts as plain Markdown and ordinary files inside a folder you control.',
						'You can edit any note in VS Code, Vim, or Obsidian, track changes in Git, or back up the folder with rsync. Noura keeps a local SQLite search index purely as a disposable cache: delete every index.sqlite file on disk and Noura rebuilds the exact same workspace state from your Markdown files.',
						'Unchanged notes stay byte-for-byte identical through open, display, and close, and stable object IDs survive file moves and renames across folders.',
					],
				},
				{
					id: 'rust-performance',
					heading:
						'Faster startup and lower memory usage in native Rust',
					paragraphs: [
						'Obsidian runs inside Electron, which bundles a full Chromium browser process and JavaScript runtime for every window. Loading a large set of community plugins for tasks, calendars, and queries adds more memory overhead and slows down cold starts.',
						'Noura is written in Rust with an immediate-mode native UI powered by egui and eframe. Opening large folders, searching across Markdown notes and transcripts, and switching between Tasks, Calendar, and notes stays fast while using substantially less RAM than an Electron workspace.',
					],
				},
				{
					id: 'open-source-and-sync',
					heading:
						'MIT open source, plus free and self-hostable encrypted sync',
					paragraphs: [
						'One of the loudest criticisms of Obsidian is that its desktop application and sync backend are proprietary, closed-source software. If you care about inspecting the code that touches your private notes, you have to take it on trust.',
						'Noura is completely open source under the MIT license, both the native Rust desktop client and the official sync server. Local features work offline forever with no account and no telemetry requirement.',
						'Just like Obsidian, you never pay to use the Noura app on your computer. You only pay if you want us to host end-to-end encrypted sync, and Noura starts with a Free tier (100 MB, 1 workspace, up to 4 members) where Obsidian Sync charges from day one. Standard ($4/mo yearly) and Plus ($8/mo yearly) match Obsidian Sync prices while adding team sharing for up to 20 members per workspace.',
						'If you prefer never to pay for hosted sync at all, run the official MIT sync server yourself on SQLite or PostgreSQL for zero license cost.',
					],
				},
				{
					id: 'comparison-table',
					heading: 'Side-by-side comparison: Noura vs. Obsidian',
					paragraphs: [
						'Both apps share a deep commitment to local Markdown ownership. They differ on defaults, plugin capabilities, source licensing, and self-hosted sync.',
					],
					table: {
						headers: ['Capability', 'Noura', 'Obsidian'],
						rows: [
							[
								'Desktop app license',
								'Free, MIT open source (Rust + egui)',
								'Free for personal & commercial use; closed source',
							],
							[
								'Performance & memory',
								'Native Rust desktop binary; fast startup and lower RAM usage',
								'Electron / Chromium runtime; higher RAM footprint as plugins grow',
							],
							[
								'Storage format',
								'Plain Markdown & workspace files on disk; disposable SQLite cache',
								'Plain Markdown files in a local vault folder',
							],
							[
								'Tasks & Calendar defaults',
								'Native built-in Tasks, Calendar & Projects Wasm plugins',
								'Requires third-party community plugins & Markdown syntax',
							],
							[
								'Plugin system',
								'Sandboxed WebAssembly (Rust or TypeScript SDK) with native UI widgets',
								'JavaScript / Electron APIs scoped to the Electron app',
							],
							[
								'Voice & Transcription',
								'Built-in local Dictation & Meeting Transcription plugins',
								'Community plugins only',
							],
							[
								'AI & MCP integration',
								'Built-in AI chat, Orbs & MCP server (BYOK or local Ollama)',
								'Community plugins only',
							],
							[
								'Hosted E2EE sync',
								'Free (100 MB), Standard $4/mo yr (1 GB), Plus $8/mo yr (10 GB)',
								'None free; Standard $4/mo yr (1 GB), Plus $8/mo yr (10 GB)',
							],
							[
								'Team workspace sharing',
								'Included in sync plans (up to 4 Free / 20 Standard & Plus)',
								'Vault sharing on paid sync plans (per-seat Publish/Catalyst extra)',
							],
							[
								'Official self-hosted sync',
								'Official MIT sync server (SQLite or PostgreSQL)',
								'None official; community plugins or third-party file sync',
							],
							[
								'Platforms',
								'macOS, Windows, Linux (mobile planned)',
								'macOS, Windows, Linux, iOS, Android',
							],
						],
					},
				},
				{
					id: 'where-obsidian-wins',
					heading: 'The practical trade-offs to weigh before switching',
					paragraphs: [
						'Obsidian is older and already ships mobile apps for iOS and Android alongside a catalog of more than 2,000 community plugins and web publishing. Noura is in active 0.4.x desktop development for macOS, Windows, and Linux while mobile clients are in progress.',
						'If mobile editing on your phone today or a niche graph plugin is non-negotiable, Obsidian fills that gap. Everywhere else, Noura gives you a faster Rust desktop app, native Tasks, Calendar, Projects, voice dictation, and meeting transcription on day one, plus MIT open-source code for both the app and sync server.',
					],
					figure: {
						src: '/blog/apps/obsidian.webp',
						alt: 'Obsidian desktop interface in dark mode with file tree, Markdown note, graph view, and linked mentions',
						caption:
							'Obsidian in dark mode with the file and tag sidebar, a Markdown note open beside the graph view, and outline and backlinks panels on the right.',
						width: 1920,
						height: 1018,
					},
				},
				{
					id: 'which-one',
					heading: 'Get started in two minutes on your own folder',
					paragraphs: [
						'You do not have to rebuild a vault or trust a closed vendor to upgrade your workspace. Download Noura free for macOS, Windows, or Linux, copy a Markdown folder to test safely, switch on Tasks and Calendar in Settings > Plugins, and keep every file byte-for-byte compatible.',
					],
				},
			],
			takeaways: [
				'Native Tasks, Projects Kanban, and Calendar ship built in without emoji task syntax.',
				'Native Rust speed uses less memory than Electron while keeping ordinary Markdown files.',
				'MIT open-source desktop app and sync server include a Free 100 MB hosted tier or $0 self-hosting.',
			],
			relatedLinks: [
				{ label: 'Explore Tasks', href: '/product/tasks/' },
				{ label: 'Explore Calendar', href: '/product/calendar/' },
				{ label: 'Linux users guide', href: '/solutions/linux/' },
			],
			faqs: [
				{
					question: 'Can I open my existing Obsidian vault folder in Noura?',
					answer:
						'Yes. Point Noura at any folder containing Markdown files on your disk. Noura reads plain Markdown notes directly and keeps unchanged files byte-for-byte identical when you open and close them. Make a backup or test on a copy first if you want zero risk while trying both side by side.',
				},
				{
					question: 'Do I have to pay anything to use Noura?',
					answer:
						'No. The desktop app is free and MIT open source on macOS, Windows, and Linux with no account required. Even hosted end-to-end encrypted sync has a Free tier (100 MB, 1 workspace, up to 4 members), and you can self-host the MIT sync server yourself at no license cost.',
				},
				{
					question:
						'How is Noura’s plugin system different from Obsidian community plugins?',
					answer:
						'In Noura, core workflows like Tasks, Projects, Calendar, AI, and Voice ship as first-party WebAssembly plugins running inside Wasmtime on the exact same SDK and capability boundary as third-party plugins. Plugins render native desktop views and request explicit user-approved permissions.',
				},
				{
					question: 'Does Noura have mobile apps yet?',
					answer:
						'Not yet. Today Noura runs natively on macOS, Windows, and Linux. Because app-core shares product logic with no UI dependency, mobile clients are planned on the roadmap.',
				},
				{
					question:
						'What happens if I only want Markdown notes without tasks or AI?',
					answer:
						'Every workflow plugin in Noura is optional and toggled per folder. Turn off Tasks, Projects, Calendar, Voice, and AI, and Noura behaves purely as a fast local Markdown editor.',
				},
			],
		},
		fr: {
			slug: 'noura-vs-obsidian',
			title:
				'Noura vs Obsidian : tâches et calendrier natifs sur vos fichiers Markdown',
			metaTitle: 'Noura vs Obsidian : tâches et calendrier natifs',
			description:
				'Comparez Noura et Obsidian : tâches et calendrier natifs en Rust, fichiers Markdown simples, licence MIT libre et synchro gratuite ou auto-hébergée.',
			category: 'Comparatif',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: '7 décembre 2026',
			readingTime: '8 min de lecture',
			author: 'L’équipe Noura',
			lead: 'Obsidian a prouvé que le Markdown local bat le nuage, mais gérer tâches et horaires oblige encore à assembler des modules fragiles. Noura garde vos dossiers Markdown et offre Tâches, Calendrier, Projets en Rust natif sous licence MIT.',
			heroVisual: {
				src: '/screens/tasks.webp',
				alt: 'L’application de bureau Noura affichant l’extension Tâches à côté des dossiers Markdown',
				caption:
					'Noura Tâches fonctionne comme une extension WebAssembly intégrée, avec une véritable interface de bureau, des filtres et des échéances enregistrées dans vos fichiers.',
				width: 2400,
				height: 1560,
			},
			sections: [
				{
					id: 'stronger-defaults',
					heading:
						'Obsidian vous force à bricoler tâches et calendrier à partir de syntaxe Markdown',
					paragraphs: [
						'Obsidian excelle pour écrire et relier des notes Markdown. La friction commence quand on veut suivre ses tâches quotidiennes, son horaire de la semaine et ses projets actifs dans le même dossier.',
						'Comme Obsidian traite chaque vue comme un document de notes, obtenir une vraie liste de tâches, un calendrier ou un tableau Kanban oblige à chercher et configurer plusieurs modules communautaires (Tasks, Dataview, Full Calendar, Kanban, Periodic Notes). Chacun a ses réglages, son rythme de mise à jour et ses particularités.',
						'Pour stocker les données dans le texte, il faut aussi adopter des conventions peu naturelles : émojis de date, de priorité ou de récurrence collés à la fin des lignes, plus des blocs de requêtes intégrés dans les notes pour afficher ce qui arrive à échéance.',
					],
					example: {
						beforeTitle: 'Syntaxe typique avec modules communautaires dans Obsidian',
						beforeCode: [
							'- [ ] Préparer la feuille de route T1 📅 2026-12-14 ⏫ 🔁 every week',
							'- [ ] Relire les demandes de tirage API 📅 2026-12-09 🔼',
							'',
							'```tasks',
							'not done',
							'due before 2026-12-16',
							'sort by priority',
							'```',
						].join('\n'),
						afterTitle: 'La même gestion de travail par défaut dans Noura',
						afterPoints: [
							'Activez Tâches, Calendrier et Projets par dossier sans rien configurer.',
							'Modifiez échéances, priorités, filtres et tableaux directement dans des vues natives.',
							'Retrouvez chaque note et enregistrement en clair en Markdown dans votre dossier.',
						],
					},
				},
				{
					id: 'native-plugins',
					heading:
						'Une architecture d’extensions pensée dès le noyau pour des outils complets',
					paragraphs: [
						'Dans Noura, les extensions ne sont pas greffées tardivement autour d’un éditeur de texte. Le noyau Rust reste volontairement minimal : il gère les fichiers locaux, l’éditeur Markdown WYSIWYG, la recherche plein texte et le moteur vocal local. Tout le reste (Tâches, Projets, Calendrier, discussion IA, Dictée, Transcription) repose sur des extensions WebAssembly.',
						'Les extensions officielles et tierces s’exécutent dans Wasmtime exactement sur la même frontière de permissions et dessinent leurs vues avec le jeu de composants natifs de Noura. Elles ne sont pas limitées à maquiller des lignes Markdown.',
						'Résultat : les modules Tâches, Calendrier et Projets de Noura offrent d’emblée une vraie expérience d’application dédiée, avec grille mensuelle, hebdomadaire ou quotidienne, tableau Kanban et liens directs vers vos notes. Et comme chaque outil reste un module, vous pouvez le désactiver dossier par dossier ou le remplacer par le vôtre en Rust ou TypeScript.',
					],
					figure: {
						src: '/screens/calendar.webp',
						alt: 'L’application Noura affichant l’extension native Calendrier reliée aux notes du dossier',
						caption:
							'Noura Calendrier affiche une vraie grille d’horaire de bureau via une extension WebAssembly officielle, appuyée sur des fichiers ordinaires.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'markdown-files',
					heading:
						'Vous conservez tous les atouts de vos simples fichiers Markdown',
					paragraphs: [
						'Avoir de meilleurs outils intégrés ne vous enferme jamais dans un format propriétaire. Noura enregistre vos notes, tâches, fiches de projet, transcriptions et entrées de calendrier sous forme de fichiers Markdown et de fichiers ordinaires sur votre disque.',
						'Ouvrez les mêmes fichiers dans VS Code, Vim ou Obsidian, suivez votre dossier avec Git ou sauvegardez-le librement. La base SQLite locale sert uniquement d’index de recherche jetable : supprimez chaque fichier index.sqlite et Noura reconstruit exactement votre espace à partir du disque.',
						'Les notes inchangées demeurent identiques octet pour octet entre l’ouverture et la fermeture, et des identifiants stables survivent aux déplacements et renommages.',
					],
				},
				{
					id: 'rust-performance',
					heading:
						'Démarrage rapide et empreinte mémoire réduite en Rust natif',
					paragraphs: [
						'Obsidian repose sur Electron, qui embarque un moteur Chromium complet et un environnement JavaScript. Dès qu’on ajoute plusieurs modules communautaires pour les tâches, les requêtes et le calendrier, la consommation de mémoire grimpe et le démarrage ralentit.',
						'Noura est écrit en Rust avec une interface native propulsée par egui et eframe. L’ouverture de gros dossiers, la recherche plein texte et le passage des notes aux vues Tâches et Calendrier restent fluides avec nettement moins de mémoire vive.',
					],
				},
				{
					id: 'open-source-and-sync',
					heading:
						'Logiciel libre sous licence MIT et synchronisation gratuite ou auto-hébergée',
					paragraphs: [
						'Le reproche le plus fréquent adressé à Obsidian porte sur son code fermé : ni l’application de bureau ni le serveur de synchronisation ne sont libres. Pour vérifier ce que fait le logiciel sur vos notes privées, il faut faire confiance à l’éditeur.',
						'Noura est entièrement libre sous licence MIT, tant l’application de bureau en Rust que le serveur officiel de synchronisation. Toutes les fonctions locales marchent hors ligne sans compte.',
						'Comme dans Obsidian, l’application reste gratuite. Vous ne payez que si vous choisissez notre hébergement chiffré de bout en bout, et Noura propose un forfait Gratuit (100 Mo, 1 espace, jusqu’à 4 membres) là où Obsidian Sync est payant dès le départ. Les forfaits Standard (4 $/mois annuel) et Plus (8 $/mois annuel) s’alignent sur les tarifs d’Obsidian Sync tout en incluant jusqu’à 20 membres par espace.',
						'Si vous ne voulez rien payer pour la synchronisation, hébergez simplement notre serveur officiel MIT sur SQLite ou PostgreSQL, sans aucuns frais de licence.',
					],
				},
				{
					id: 'comparison-table',
					heading: 'Comparatif côte à côte : Noura vs Obsidian',
					paragraphs: [
						'Les deux applications partagent l’attachement aux fichiers Markdown locaux. Elles divergent sur les valeurs par défaut, le modèle d’extensions, la licence et l’auto-hébergement.',
					],
					table: {
						headers: ['Critère', 'Noura', 'Obsidian'],
						rows: [
							[
								'Licence de l’application',
								'Gratuit et libre (licence MIT, Rust + egui)',
								'Gratuit en usage personnel et commercial ; code fermé',
							],
							[
								'Performances et mémoire',
								'Application native en Rust ; démarrage vif et faible usage RAM',
								'Moteur Electron / Chromium ; consommation mémoire plus élevée',
							],
							[
								'Format des fichiers',
								'Fichiers Markdown et fichiers ordinaires sur disque ; cache SQLite jetable',
								'Fichiers Markdown simples dans un coffre local',
							],
							[
								'Tâches et calendrier par défaut',
								'Extensions WebAssembly natives Tâches, Calendrier et Projets intégrées',
								'Modules communautaires et syntaxe Markdown à configurer',
							],
							[
								'Modèle d’extensions',
								'WebAssembly isolé (SDK Rust ou TypeScript) avec interface native',
								'Extensions JavaScript dans l’application Electron',
							],
							[
								'Voix et transcription',
								'Dictée vocale et transcription de réunions locales intégrées',
								'Modules tiers uniquement',
							],
							[
								'IA et serveur MCP',
								'Chat IA, Orbs et serveur MCP intégrés (vos clés API ou Ollama local)',
								'Modules tiers uniquement',
							],
							[
								'Synchronisation chiffrée hébergée',
								'Gratuit (100 Mo), Standard 4 $/mois an (1 Go), Plus 8 $/mois an (10 Go)',
								'Aucun forfait gratuit ; Standard 4 $/mois an (1 Go), Plus 8 $/mois an (10 Go)',
							],
							[
								'Partage d’équipe',
								'Inclus (jusqu’à 4 membres Gratuit / 20 Standard et Plus)',
								'Partage de coffre inclus avec la synchronisation payante',
							],
							[
								'Serveur de synchro officiel libre',
								'Serveur officiel sous licence MIT (SQLite ou PostgreSQL)',
								'Aucun serveur officiel libre ; bricolage via modules ou tiers',
							],
							[
								'Plateformes',
								'macOS, Windows, Linux (mobile prévu)',
								'macOS, Windows, Linux, iOS, Android',
							],
						],
					},
				},
				{
					id: 'where-obsidian-wins',
					heading: 'Les compromis à garder en tête avant de passer à Noura',
					paragraphs: [
						'Obsidian possède déjà des applications iOS et Android mûres ainsi qu’un répertoire de plus de 2 000 modules communautaires. Noura est en version alpha active (0.4.x) sur macOS, Windows et Linux pendant que le client mobile suit sa feuille de route.',
						'Si l’édition sur téléphone dès aujourd’hui ou un module communautaire précis est indispensable, Obsidian couvre ce besoin. Pour tout le reste, Noura vous donne un binaire Rust plus rapide, des outils natifs pour les tâches, le calendrier, les projets, la dictée vocale et la transcription de réunions dès l’ouverture, sous licence MIT libre pour le client et le serveur.',
					],
					figure: {
						src: '/blog/apps/obsidian.webp',
						alt: 'Interface bureau d’Obsidian en mode sombre avec explorateur de fichiers, note Markdown, graphe et mentions liées',
						caption:
							'Obsidian en mode sombre avec les fichiers et étiquettes à gauche, une note Markdown face à la vue graphe, puis le plan et les rétro-liens à droite.',
						width: 1920,
						height: 1018,
					},
				},
				{
					id: 'which-one',
					heading: 'Démarrer en deux minutes sur votre propre dossier',
					paragraphs: [
						'Inutile de convertir votre coffre ni de créer un compte. Téléchargez Noura gratuitement sur macOS, Windows ou Linux, ouvrez une copie de votre dossier Markdown, activez Tâches et Calendrier dans Réglages > Extensions et retrouvez instantanément la vitesse de Rust.',
					],
				},
			],
			takeaways: [
				'Tâches, tableaux Projets et Calendrier fonctionnent nativement sans syntaxe à émojis.',
				'Le binaire Rust consomme moins de RAM qu’Electron sur vos propres fichiers Markdown.',
				'Licence MIT pour client et serveur, avec forfait Gratuit (100 Mo) ou auto-hébergement à 0 $.',
			],
			relatedLinks: [
				{ label: 'Découvrir Tâches', href: '/fr/product/tasks/' },
				{ label: 'Découvrir Calendrier', href: '/fr/product/calendar/' },
				{ label: 'Noura pour Linux', href: '/fr/solutions/linux/' },
			],
			faqs: [
				{
					question:
						'Puis-je ouvrir mon coffre Obsidian actuel dans Noura ?',
					answer:
						'Oui. Il suffit de pointer Noura vers un dossier contenant des fichiers Markdown. Noura lit vos notes directement et laisse les fichiers non modifiés identiques octet pour octet. Pour essayer sans risque, testez d’abord sur une copie de votre dossier.',
				},
				{
					question:
						'Est-ce que Noura reste gratuit sans payer la synchronisation ?',
					answer:
						'Oui. L’application de bureau est gratuite et libre sous licence MIT sur macOS, Windows et Linux, sans aucun compte. La synchronisation chiffrée hébergée offre aussi un forfait Gratuit (100 Mo, 1 espace, jusqu’à 4 membres), et le serveur officiel MIT s’auto-héberge gratuitement.',
				},
				{
					question:
						'Qu’est-ce qui distingue les extensions de Noura de celles d’Obsidian ?',
					answer:
						'Dans Noura, Tâches, Projets, Calendrier, IA et Voix sont de véritables extensions WebAssembly isolées dans Wasmtime sur le même SDK public que les auteurs tiers. Elles affichent des écrans natifs dédiés et demandent des permissions approuvées par l’utilisateur.',
				},
				{
					question: 'Noura existe-t-il sur iOS et Android ?',
					answer:
						'Pas encore. Noura fonctionne aujourd’hui nativement sur macOS, Windows et Linux. La logique applicative vit dans un noyau Rust indépendant de l’interface pour préparer les versions mobiles.',
				},
				{
					question:
						'Que faire si je veux seulement un éditeur Markdown sans tâches ni IA ?',
					answer:
						'Chaque extension s’active ou se désactive par dossier. Coupez Tâches, Projets, Calendrier, Voix et IA, et Noura redevient un éditeur Markdown minimaliste et rapide.',
				},
			],
		},
	},
	'noura-vs-notion': {
		en: {
			slug: 'noura-vs-notion',
			title:
				'Noura vs. Notion: A Workspace for Humans and AI Without a Proprietary Database',
			metaTitle: 'Noura vs. Notion: Open Markdown Workspace With No Lock-In',
			description:
				'Compare Noura and Notion on fast folder setup, plain Markdown portability over closed databases, local meeting transcription, MIT code, and sync cost.',
			category: 'Comparison',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: 'December 7, 2026',
			readingTime: '8 min read',
			author: 'Noura Team',
			lead: 'Notion packs notes, tasks, and calendar into nested blocks and a closed cloud database that rarely feels effortless to start. Noura puts notes, Tasks, Calendar, local Meeting Transcription, and AI inside one plain Markdown folder on your laptop.',
			heroVisual: {
				src: '/screens/ai.webp',
				alt: 'Noura AI assistant answering questions using plain Markdown notes in the local workspace folder',
				caption:
					'Noura acts as a shared brain for humans and AI grounded in ordinary Markdown files in your folder.',
				width: 2400,
				height: 1560,
			},
			sections: [
				{
					id: 'getting-started',
					heading:
						'Why Notion feels awkward to start, and why folders just click',
					paragraphs: [
						'People try Notion because having notes, tasks, project boards, and a calendar together is genuinely useful. The problem is that Notion forces you to learn its custom object model before simple work flows smoothly.',
						'In Notion, everything is a block inside a page, pages live inside other pages, and structured workflows ask you to build databases, relations, linked views, and templates. For many people, that hierarchy never quite clicks. You spend your morning reorganizing pages inside pages instead of finishing the work inside them.',
						'Noura flips that starting point. You already know how folders and Markdown files work. Open any folder on your computer, start writing in the WYSIWYG Markdown editor, and turn on native Tasks, Projects, or Calendar for that folder whenever you need structure.',
					],
				},
				{
					id: 'no-proprietary-database',
					heading:
						'A shared brain for your company and AI stored as ordinary files',
					paragraphs: [
						'Notion markets itself as the workspace and shared brain for teams and AI. Companies use Notion as their central database because docs, tasks, and knowledge live together. The catch is that your workspace lives inside a closed, proprietary cloud database.',
						'If you ever want to leave Notion, back everything up cleanly, or move workflows into local scripts and coding agents, exporting gives you flattened Markdown zips and CSV dumps that break database relations and leave formatting artifacts behind.',
						'Noura works as a shared brain for humans and AI too, except it never locks your knowledge inside a vendor database. Every note, task, project brief, calendar record, and meeting transcript sits as a standard Markdown or workspace file inside a real folder on your laptop. You can copy that folder, paste it to an external drive, commit it to Git, or open any note in another editor in an instant.',
					],
					example: {
						beforeTitle: 'Moving your workspace out of Notion',
						beforeCode: [
							'1. Open Settings -> Export workspace as Markdown & CSV',
							'2. Wait for the server bundle download',
							'3. Unpack nested folders full of UUID suffixes',
							'4. Rebuild broken database relations & calendar views by hand',
						].join('\n'),
						afterTitle: 'Moving or backing up a Noura workspace',
						afterPoints: [
							'Your files are already standard Markdown and ordinary files on your laptop.',
							'Copy and paste the folder anywhere, or track every change with Git in seconds.',
							'Delete Noura’s index.sqlite cache at any time; Noura rebuilds state cleanly from disk.',
						],
					},
				},
				{
					id: 'customizable-plugins',
					heading:
						'Open-source customizability instead of being stuck with what the vendor gives you',
					paragraphs: [
						'Notion is proprietary software with a fixed feature set. Outside linking external API scripts or embedding web pages, you cannot change how Notion works, inspect its internals, or swap out its built-in views. You are stuck with whatever workflows Notion decides to ship.',
						'Noura is MIT open source and assembled from modular WebAssembly plugins on top of a tiny Rust core. Every built-in tool, including Tasks, Projects, Calendar, AI chat, Dictation, and Meeting Transcription, uses the exact same public Rust and TypeScript plugin SDK available to anyone.',
						'Enable only the plugins a folder needs, replace a built-in plugin with a community alternative, or build your own plugin with native desktop UI panels grounded in your workspace files.',
					],
				},
				{
					id: 'native-rust-and-ai',
					heading:
						'Native Rust speed, local meeting transcription, and AI without lock-in',
					paragraphs: [
						'Because Notion is a cloud web app wrapped for desktop, opening workspaces depends on an internet connection and browser runtime overhead. Noura is built natively in Rust with egui. Startup is instant, local search across Markdown notes and transcripts runs offline, and memory usage stays light.',
						'One of Notion’s flagship features is AI Meeting Notes, which transcribes and summarizes meetings in the cloud. Full access requires Notion Business ($20 per member per month yearly). Noura ships its own built-in Meeting Transcription plugin too, completely free in the MIT desktop app: it captures microphone and system audio directly on your computer and saves searchable Markdown transcripts right into your workspace folder without uploading audio to vendor servers.',
						'Pair those local transcripts with voice dictation, AI chat, Orbs automations, and the built-in MCP server. Connect your own API keys stored securely in your operating system keychain (OpenAI, Anthropic, Google Gemini, OpenRouter, or any compatible endpoint), run completely offline with local Ollama models, or connect Claude Desktop and Cursor through noura-mcp over your real files.',
					],
					figure: {
						src: '/screens/files.webp',
						alt: 'Noura desktop app showing a clean workspace folder tree beside an open Markdown note',
						caption:
							'Your entire Noura workspace lives as plain Markdown and ordinary files in a laptop folder you can copy and paste anywhere.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'open-source-and-pricing',
					heading:
						'MIT open source and account-based sync instead of per-seat pricing',
					paragraphs: [
						'Notion is closed-source cloud software. On Notion Plus ($10 per member per month yearly) you only get a limited trial of Notion AI; full Notion AI and AI Meeting Notes require Business at $20 per member per month yearly, so a 10-person team pays $2,400 per year.',
						'Noura’s desktop app and official sync server are both open source under the MIT license. The desktop app is free on macOS, Windows, and Linux with no account required.',
						'If you want multi-device or team sync, Noura offers end-to-end encrypted hosted sync priced per account rather than per seat: Free ($0/mo, 100 MB, 1 workspace, up to 4 members), Standard ($4/mo yearly, 1 GB, up to 20 members), and Plus ($8/mo yearly, 10 GB or 100 GB at $16/mo yearly, 10 workspaces, up to 20 members). You can also self-host the official MIT sync server on SQLite or PostgreSQL for zero software cost.',
					],
				},
				{
					id: 'comparison-table',
					heading: 'Side-by-side comparison: Noura vs. Notion',
					paragraphs: [
						'Notion and Noura both combine notes, tasks, projects, calendar, and AI. They take opposite approaches to file ownership, source licensing, and pricing.',
					],
					table: {
						headers: ['Capability', 'Noura', 'Notion'],
						rows: [
							[
								'Data storage & portability',
								'Plain Markdown & workspace files in a normal folder; copy-paste anywhere',
								'Proprietary cloud database; manual Markdown/CSV export',
							],
							[
								'Mental model',
								'Folders, files, and optional per-folder Wasm tools (Tasks, Projects, Calendar)',
								'Nested blocks, pages inside pages, relational databases, linked views',
							],
							[
								'License & transparency',
								'MIT open source (Rust desktop app + official sync server)',
								'Proprietary closed-source cloud platform',
							],
							[
								'Customizability & plugins',
								'Replaceable WebAssembly plugins (Rust or TypeScript SDK) with native UI',
								'Closed feature set; stuck with built-in views and external API embeds',
							],
							[
								'Performance & offline',
								'Native Rust + egui binary; full offline use and low RAM usage',
								'Cloud-first web/Electron wrapper; limited offline mode',
							],
							[
								'Tasks, Projects & Calendar',
								'Built-in native Wasm plugins reading and writing workspace files',
								'Databases, Kanban views, plus separate Notion Calendar app',
							],
							[
								'AI & Meeting Transcription',
								'Free local Meeting Transcription (mic + system audio), Dictation, BYOK / Ollama AI, Orbs & MCP',
								'Flagship AI Meeting Notes & full Notion AI require Business ($20/member/mo yr)',
							],
							[
								'Sync privacy',
								'Zero-knowledge end-to-end encrypted sync (client encrypts before upload)',
								'Cloud-encrypted in transit & at rest by vendor (not E2EE)',
							],
							[
								'Team pricing',
								'Per account: Free ($0, up to 4), Standard ($4/mo yr, up to 20), Plus ($8/mo yr)',
								'Per seat: Plus $10/member/mo yr, Business $20/member/mo yr',
							],
							[
								'Self-hosting',
								'Official MIT sync server on SQLite or PostgreSQL',
								'None (hosted cloud only)',
							],
							[
								'Platforms',
								'macOS, Windows, Linux (mobile planned)',
								'Web, macOS, Windows, iOS, Android',
							],
						],
					},
				},
				{
					id: 'where-notion-wins',
					heading: 'The practical trade-offs to consider',
					paragraphs: [
						'Notion runs in any browser and already offers iOS and Android apps, SAML SSO, and complex spreadsheet formulas for large organizations. Noura is in active 0.4.x development on macOS, Windows, and Linux with mobile clients on the roadmap.',
						'Unless browser access and multi-table rollups matter more than owning your data, Noura gives you a calmer, faster, MIT open-source workspace on your own files with zero per-seat cost.',
					],
					figure: {
						src: '/blog/apps/notion.webp',
						alt: 'Notion page showing a team stand-up note with toggle action items and a tasks-by-status bar chart',
						caption:
							'A Notion stand-up page combining nested toggle lists for action items with an embedded bar chart tracking tasks by status.',
						width: 1920,
						height: 1300,
					},
				},
				{
					id: 'which-one',
					heading: 'Get started in two minutes with one folder',
					paragraphs: [
						'Skip rebuilding your day inside nested blocks and proprietary cloud databases. Download Noura free on macOS, Windows, or Linux, open a normal folder on your laptop, turn on Tasks, Projects, Calendar, Transcription, or AI per folder, and keep full control over every file.',
					],
				},
			],
			takeaways: [
				'Ordinary laptop folders replace Notion’s nested blocks and proprietary cloud database.',
				'MIT open source with customizable WebAssembly plugins plus free local meeting transcription.',
				'Account-based encrypted sync includes up to 20 members instead of $10 to $20 per-seat pricing.',
			],
			relatedLinks: [
				{ label: 'Explore Meeting Transcription', href: '/product/transcription/' },
				{ label: 'Local AI & MCP', href: '/product/ai/' },
				{ label: 'Compare sync pricing', href: '/pricing/' },
			],
			faqs: [
				{
					question:
						'Can I move a company or personal knowledge base off Notion cleanly later?',
					answer:
						'With Notion, exporting complex workspaces produces flattened Markdown files and CSV tables with UUID suffixes. With Noura, there is nothing to export: your workspace is already a standard folder of Markdown files on disk that you can copy, paste, back up, or open in another app anytime.',
				},
				{
					question:
						'Why is Noura easier to get started with than Notion?',
					answer:
						'You do not have to learn nested blocks or build custom database templates just to organize notes, tasks, and dates. Open a folder on your computer and toggle Tasks, Projects, Calendar, Voice, or AI per folder.',
				},
				{
					question: 'How does Noura compare to Notion pricing for a team?',
					answer:
						'Notion charges per seat ($10/member/mo yearly on Plus, $20/member/mo yearly on Business with full Notion AI). Noura charges zero per-seat fees: hosted E2EE sync starts free for up to 4 members and covers up to 20 members on Standard ($4/mo yearly) or Plus ($8/mo yearly), or $0 in software fees if you self-host.',
				},
				{
					question:
						'Does Noura charge extra for AI chat or meeting transcription?',
					answer:
						'No. Local voice dictation and local meeting transcription run on your machine for free. AI chat and Orbs use your own API keys or local Ollama models with zero markup from Noura.',
				},
				{
					question: 'Does Noura work offline without a browser?',
					answer:
						'Yes. Noura is a native Rust desktop application, not a cloud web wrapper. Reading, writing, full-text search, Tasks, Projects, Calendar, dictation, transcription, and Ollama AI all run offline without an account.',
				},
			],
		},
		fr: {
			slug: 'noura-vs-notion',
			title:
				'Noura vs Notion : un espace pour les humains et l’IA sans base de données fermée',
			metaTitle: 'Noura vs Notion : espace Markdown sans verrouillage',
			description:
				'Comparez Noura et Notion : démarrage simple par dossiers, fichiers Markdown portables, transcription locale de réunions, licence MIT et tarifs sans par-siège.',
			category: 'Comparatif',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: '7 décembre 2026',
			readingTime: '8 min de lecture',
			author: 'L’équipe Noura',
			lead: 'Notion réunit notes, tâches et calendrier dans des blocs imbriqués et une base propriétaire difficile à quitter. Noura rassemble notes Markdown, Tâches, Calendrier, transcription locale et IA dans un simple dossier sur votre ordinateur.',
			heroVisual: {
				src: '/screens/ai.webp',
				alt: 'L’assistant IA de Noura travaillant directement sur les notes Markdown du dossier local',
				caption:
					'Noura offre un cerveau partagé pour les humains et l’IA appuyé sur de vrais fichiers Markdown dans votre dossier.',
				width: 2400,
				height: 1560,
			},
			sections: [
				{
					id: 'getting-started',
					heading:
						'Pourquoi Notion complique le premier pas, et pourquoi les dossiers restent simples',
					paragraphs: [
						'Si autant de gens essaient Notion, c’est parce qu’avoir notes, tâches, suivi de projets et calendrier au même endroit est vraiment pratique. Le frein vient du modèle mental imposé dès le départ.',
						'Dans Notion, tout repose sur des blocs, des pages imbriquées dans d’autres pages, des bases de données, des relations et des vues liées. Pour beaucoup d’utilisateurs, cette mécanique ne clique jamais vraiment : on passe plus de temps à bricoler la structure de son espace qu’à avancer dans ses dossiers.',
						'Noura part de ce que tout le monde maîtrise déjà : des dossiers et des fichiers Markdown ordinaires sur votre disque. Ouvrez un dossier, rédigez en Markdown WYSIWYG, et activez Tâches, Projets ou Calendrier sur ce dossier au moment où vous en avez besoin.',
					],
				},
				{
					id: 'no-proprietary-database',
					heading:
						'Un cerveau pour votre équipe et l’IA enregistré en fichiers normaux sur votre ordinateur',
					paragraphs: [
						'Notion se présente comme le cerveau connecté de votre entreprise pour vos équipes et votre IA. Des milliers d’équipes en font leur base centrale, sauf que cette base demeure enfermée dans le nuage propriétaire de Notion.',
						'Le jour où vous voulez changer d’outil, sauvegarder vos archives proprement ou brancher vos propres scripts, l’exportation produit des paquets Markdown et CSV aplatis qui cassent les relations et laissent des identifiants partout.',
						'Noura offre ce même cerveau partagé pour les humains et l’IA, mais sur de simples fichiers Markdown et ordinaires dans un dossier sur votre portable. Copiez le dossier, collez-le sur un autre disque, suivez-le dans Git ou ouvrez une note dans un autre éditeur : tout fonctionne instantanément parce que ce sont de vrais fichiers.',
					],
					example: {
						beforeTitle: 'Quitter Notion ou archiver son espace',
						beforeCode: [
							'1. Ouvrir Paramètres -> Exporter tout l’espace en Markdown et CSV',
							'2. Attendre la génération de l’archive serveur',
							'3. Décompresser des sous-dossiers remplis de suffixes UUID',
							'4. Reconstruire à la main les relations et vues perdues',
						].join('\n'),
						afterTitle: 'Déplacer ou sauvegarder un espace Noura',
						afterPoints: [
							'Vos notes et données sont déjà des fichiers Markdown standards sur votre ordinateur.',
							'Copiez et collez le dossier où vous voulez, ou suivez chaque changement avec Git.',
							'Supprimez le cache index.sqlite quand vous voulez ; Noura le reconstruit depuis le disque.',
						],
					},
				},
				{
					id: 'customizable-plugins',
					heading:
						'Personnalisable par code libre et extensions, sans subir un outil figé',
					paragraphs: [
						'Notion est une plateforme fermée dont l’interface et les fonctions restent fixes. Hormis quelques scripts via l’API ou des pages web intégrées, vous ne pouvez ni inspecter son fonctionnement ni remplacer ses écrans : vous êtes limité à ce que Notion choisit de vous offrir.',
						'Noura est libre sous licence MIT et bâti par assemblage d’extensions WebAssembly sur un noyau Rust minimal. Tâches, Projets, Calendrier, IA, Dictée et Transcription utilisent exactement le même SDK public Rust et TypeScript que n’importe quel développeur.',
						'Activez uniquement ce qu’un dossier réclame, remplacez une extension intégrée ou créez votre propre module avec de vraies vues de bureau branchées sur vos fichiers.',
					],
				},
				{
					id: 'native-rust-and-ai',
					heading:
						'Vitesse native en Rust, transcription de réunions locale et IA sans enfermement',
					paragraphs: [
						'Comme Notion est une application web infonuagique emballée pour le bureau, son fonctionnement dépend du réseau et de la lourdeur du navigateur. Noura est compilé nativement en Rust avec egui : le lancement est instantané, la recherche plein texte fonctionne hors ligne et l’empreinte mémoire reste légère.',
						'Notion met beaucoup de l’avant ses notes de réunion avec transcription IA, mais l’accès complet exige le forfait Business à 20 $/membre/mois annuel et passe par ses serveurs. Noura intègre aussi la transcription de réunions gratuitement dans l’application MIT : elle capte microphone et audio système directement sur votre ordinateur et écrit la transcription Markdown dans votre dossier, sans rien envoyer dans un nuage tiers.',
						'Combinez ces transcriptions avec la dictée vocale locale, le chat IA, les Orbs et le serveur MCP intégré. Branchez vos clés API enregistrées dans le trousseau du système (OpenAI, Anthropic, Google Gemini, OpenRouter), travaillez hors ligne avec Ollama ou reliez Claude Desktop et Cursor via noura-mcp directement à vos fichiers locaux.',
					],
					figure: {
						src: '/screens/files.webp',
						alt: 'L’application Noura affichant une arborescence de dossiers et une note Markdown ouverte',
						caption:
							'Tout votre espace Noura vit en fichiers Markdown standards dans un dossier sur votre portable que vous copiez en un instant.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'open-source-and-pricing',
					heading:
						'Licence MIT et synchronisation par compte sans facturation par siège',
					paragraphs: [
						'Notion est un logiciel propriétaire à code fermé facturé par utilisateur. Sur Notion Plus (10 $/membre/mois annuel), l’IA reste limitée à un essai ; il faut passer à Business à 20 $/membre/mois annuel pour débloquer Notion AI complet, soit 2 400 $ par an pour 10 personnes.',
						'Dans Noura, l’application de bureau et le serveur de synchronisation officiel sont tous deux libres sous licence MIT. L’application fonctionne gratuitement sur macOS, Windows et Linux sans compte.',
						'Pour synchroniser entre appareils ou en équipe, Noura propose une synchronisation chiffrée de bout en bout facturée par compte, non par siège : Gratuit (0 $/mois, 100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois annuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel, 10 Go ou 100 Go à 16 $/mois annuel, 10 espaces, jusqu’à 20 membres). Vous pouvez aussi auto-héberger le serveur officiel MIT sur SQLite ou PostgreSQL pour 0 $ de licence.',
					],
				},
				{
					id: 'comparison-table',
					heading: 'Comparatif côte à côte : Noura vs Notion',
					paragraphs: [
						'Notion et Noura réunissent notes, tâches, projets, calendrier et IA, mais reposent sur des choix opposés pour la propriété des données, le code source et les tarifs.',
					],
					table: {
						headers: ['Critère', 'Noura', 'Notion'],
						rows: [
							[
								'Stockage et portabilité',
								'Fichiers Markdown et ordinaires dans un dossier ; copier-coller instantané',
								'Base de données infonuagique propriétaire ; export Markdown/CSV limité',
							],
							[
								'Modèle mental',
								'Dossiers, fichiers et extensions Wasm par dossier (Tâches, Projets, Calendrier)',
								'Blocs imbriqués, pages dans des pages, bases relationnelles et vues liées',
							],
							[
								'Licence et transparence',
								'Libre sous licence MIT (client Rust + serveur officiel)',
								'Plateforme propriétaire à code fermé',
							],
							[
								'Personnalisation et extensions',
								'Extensions WebAssembly remplaçables (SDK Rust ou TypeScript) avec vues natives',
								'Produit fermé ; vous êtes limité aux vues fournies par l’éditeur',
							],
							[
								'Performances et hors ligne',
								'Binaire natif Rust + egui ; travail hors ligne complet et faible RAM',
								'Application web/Electron infonuagique ; mode hors ligne restreint',
							],
							[
								'Tâches, Projets et Calendrier',
								'Extensions WebAssembly natives appuyées sur vos fichiers locaux',
								'Bases de données, vues Kanban et application séparée Notion Calendar',
							],
							[
								'IA et transcription',
								'Transcription locale gratuite (micro + audio système), dictée, IA (clés ou Ollama), Orbs et MCP',
								'Notes de réunion et Notion AI complet réservés à Business (20 $/siège/mois an)',
							],
							[
								'Confidentialité',
								'Synchronisation chiffrée de bout en bout (déchiffrée uniquement sur vos appareils)',
								'Chiffrement géré côté fournisseur dans le nuage (pas de bout en bout)',
							],
							[
								'Tarifs en équipe',
								'Par compte : Gratuit (0 $, 4 membres), Standard (4 $/mois an, 20), Plus (8 $/mois an)',
								'Par siège : Plus 10 $/membre/mois an, Business 20 $/membre/mois an',
							],
							[
								'Auto-hébergement',
								'Serveur officiel MIT sur SQLite ou PostgreSQL',
								'Aucun (nuage hébergé uniquement)',
							],
							[
								'Plateformes',
								'macOS, Windows, Linux (mobile prévu)',
								'Web, macOS, Windows, iOS, Android',
							],
						],
					},
				},
				{
					id: 'where-notion-wins',
					heading: 'Les compromis à garder en tête',
					paragraphs: [
						'Notion tourne dans n’importe quel navigateur et propose déjà des applications iOS et Android, le SSO SAML et des formules relationnelles complexes. Noura se concentre d’abord sur sa version 0.4.x native pour macOS, Windows et Linux en attendant l’arrivée du mobile.',
						'À moins d’avoir absolument besoin d’un accès navigateur ou de tableaux croisés complexes dès aujourd’hui, Noura vous offre un espace plus vif, personnalisable, libre sous licence MIT et hébergé dans vos propres dossiers sans taxe par siège.',
					],
					figure: {
						src: '/blog/apps/notion.webp',
						alt: 'Page Notion d’une réunion quotidienne avec listes dépliables et graphique en barres des tâches par statut',
						caption:
							'Page Notion de point quotidien mêlant listes dépliables d’actions et graphique en barres des tâches classées par statut.',
						width: 1920,
						height: 1300,
					},
				},
				{
					id: 'which-one',
					heading: 'Démarrer en deux minutes avec un simple dossier',
					paragraphs: [
						'Inutile de passer des heures à bricoler des blocs ou à confier la mémoire de votre entreprise à une base fermée. Téléchargez Noura gratuitement sur macOS, Windows ou Linux, ouvrez un simple dossier et activez Tâches, Projets, Calendrier, transcription locale et IA en quelques clics.',
					],
				},
			],
			takeaways: [
				'Des dossiers standards remplacent les blocs imbriqués et la base propriétaire de Notion.',
				'Code libre MIT, extensions WebAssembly sur mesure et transcription locale gratuite incluse.',
				'Synchro chiffrée facturée par compte jusqu’à 20 membres au lieu de 10 $ à 20 $/siège.',
			],
			relatedLinks: [
				{ label: 'Transcription de réunions', href: '/fr/product/transcription/' },
				{ label: 'IA locale et MCP', href: '/fr/product/ai/' },
				{ label: 'Comparer les tarifs', href: '/fr/pricing/' },
			],
			faqs: [
				{
					question:
						'Est-ce vraiment possible de copier-coller tout mon espace Noura comme un simple dossier ?',
					answer:
						'Oui. Chaque note, tâche, fiche de projet, transcription et entrée de calendrier vit sous forme de fichier standard dans le dossier choisi sur votre disque. Copiez ce dossier vers un autre ordinateur, un disque externe ou un dépôt Git quand vous le souhaitez.',
				},
				{
					question:
						'Pourquoi Noura est-il plus simple à démarrer que Notion ?',
					answer:
						'Vous n’avez pas à comprendre les blocs imbriqués ni à construire des modèles de bases relationnelles pour gérer vos journées. Ouvrez un dossier ordinaire et activez Tâches, Projets, Calendrier, Voix ou IA selon vos besoins.',
				},
				{
					question:
						'Comment les tarifs de Noura se comparent-ils à ceux de Notion en équipe ?',
					answer:
						'Notion facture par utilisateur (10 $/membre/mois annuel sur Plus, 20 $/membre/mois annuel sur Business avec Notion AI complet). Noura facture par compte : la synchronisation chiffrée inclut jusqu’à 4 membres gratuitement et jusqu’à 20 membres sur Standard (4 $/mois annuel) ou Plus (8 $/mois annuel), ou 0 $ en auto-hébergement MIT.',
				},
				{
					question:
						'L’IA et la transcription de réunions coûtent-elles un supplément dans Noura ?',
					answer:
						'Non. La dictée vocale et la transcription de réunions tournent gratuitement en local sur votre machine. Le chat IA et les Orbs utilisent vos propres clés API ou Ollama sans marge de Noura.',
				},
				{
					question: 'Noura fonctionne-t-il sans connexion internet ?',
					answer:
						'Oui. Noura est une application native en Rust, pas un onglet web. Édition Markdown, recherche plein texte, Tâches, Projets, Calendrier, dictée, transcription et modèles Ollama tournent entièrement hors ligne sans compte.',
				},
			],
		},
	},
	'noura-vs-clickup': {
		en: {
			slug: 'noura-vs-clickup',
			title:
				'Noura vs. ClickUp: The Open-Source Alternative Built in Rust',
			metaTitle: 'Noura vs. ClickUp: Open-Source Alternative Built in Rust',
			description:
				'Compare Noura as an open-source ClickUp alternative written in Rust with native Tasks, Calendar, WebAssembly plugins, local transcription, and MIT sync.',
			category: 'Comparison',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: 'December 7, 2026',
			readingTime: '8 min read',
			author: 'Noura Team',
			lead: 'ClickUp tries to replace every team tool in one heavy closed-source cloud interface with rising per-user bills. Noura is the MIT open-source ClickUp alternative written in Rust, combining native speed, plain Markdown folders, and extensible WebAssembly plugins.',
			heroVisual: {
				src: '/screens/calendar.webp',
				alt: 'Noura desktop app showing the native Calendar view linked to tasks and project notes in a local folder',
				caption:
					'Noura ships native Calendar, Tasks, Projects, Notes, Voice, and AI as modular WebAssembly plugins over plain Markdown files.',
				width: 2400,
				height: 1560,
			},
			sections: [
				{
					id: 'open-source-alternative',
					heading:
						'The open-source alternative to ClickUp, without the cloud clutter',
					paragraphs: [
						'Teams look at ClickUp when juggling separate tools for docs, task lists, Kanban boards, schedules, and meeting notes gets exhausting. ClickUp bundles those workflows, yet traps all of them inside a proprietary cloud platform controlled by one vendor.',
						'Noura takes the same goal and fixes the foundation. Both the Noura desktop application and its official sync server are MIT open source. Your docs, task lists, project boards, calendar entries, and meeting transcripts live as ordinary Markdown files in a folder you own.',
						'No vendor holds your company knowledge hostage, no surprise pricing tier gates basic workflows, and any workspace opens calmly without 40 nested sidebar switches.',
					],
				},
				{
					id: 'rust-speed-and-memory',
					heading:
						'Written in Rust: instant speed and lower memory than ClickUp’s cloud app',
					paragraphs: [
						'ClickUp runs as a sprawling web application wrapped for desktop. Every view transition, filter update, and doc load pulls state over the network through a heavy browser engine. Under real workloads, teams feel lag, loading spinners, and steep RAM usage.',
						'Noura is written natively in Rust with egui and eframe, paired with a local Rust speech kernel and an optional SQLite full-text search index that rebuilds from your files. Switching folders, filtering tasks, searching notes, and typing run at native desktop frame rates offline, using far less memory than a browser-based project suite.',
						'Both the Noura client and official MIT sync server are built in Rust for low latency and predictable resource usage whether you sync with our hosted E2EE service or your own server.',
					],
					figure: {
						src: '/blog/apps/clickup.webp',
						alt: 'ClickUp workspace showing spaces, channels, and a task list grouped by status with List, Board, and Gantt views',
						caption:
							'ClickUp displaying spaces, chat channels, and direct messages beside a Marketing task list with assignees, labels, priorities, and Board/Gantt view tabs.',
						width: 1920,
						height: 1280,
					},
				},
				{
					id: 'what-noura-ships',
					heading:
						'What Noura includes right now out of the box',
					paragraphs: [
						'You do not need to wait years or wire half a dozen integrations just to run daily work. Noura already ships a complete everyday workspace straight after install:',
					],
					bullets: [
						'WYSIWYG Markdown Notes & Local Folders: Edit rich Markdown cleanly beside PDFs and ordinary files, with stable object IDs across renames and full compatibility with VS Code or Git.',
						'Tasks & Projects: Manage task lists, priorities, due dates, filters, project briefs, and Kanban boards backed directly by readable workspace files.',
						'Calendar: Switch cleanly between month, week, and day grids linked to your workspace deadlines and notes.',
						'Dictation & Meeting Transcription: Capture microphone and system audio locally on your laptop and save searchable Markdown transcripts inside your folder without cloud uploads.',
						'AI Chat, Orbs & MCP: Run local Ollama models offline or bring your own keys in the OS keychain, automate recurring summaries with Orbs, and connect Claude Desktop or Cursor through noura-mcp.',
					],
					figure: {
						src: '/screens/tasks.webp',
						alt: 'Noura native Tasks view displaying organized tasks, statuses, and priorities inside a workspace folder',
						caption:
							'Noura’s Tasks plugin renders a fast native task manager backed directly by Markdown files in your folder.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'build-any-clickup-feature',
					heading:
						'Everything is a plugin: build any ClickUp workflow on top of Noura',
					paragraphs: [
						'ClickUp tries to ship every possible feature for every team inside one rigid web UI, leaving your workspace noisy with buttons you ignore while missing the one custom workflow your team actually cares about.',
						'Noura takes the opposite architectural bet. The Rust core stays small and focused on files, search, and editing. Tasks, Projects, Calendar, AI, Dictation, and Transcription all ship as optional WebAssembly plugins compiled to WIT components running inside Wasmtime on a public SDK.',
						'Start simple per folder with only the plugins you use today. When your team wants another workflow ClickUp offers, such as sprint velocity boards, client intake forms, time tracking logs, or custom CRM tables, build or install a WebAssembly plugin in Rust or TypeScript that renders native desktop widgets directly over your Markdown workspace.',
					],
					example: {
						beforeTitle: 'Customizing workflows in ClickUp',
						beforeCode: [
							'1. Enable workspace-wide ClickApps & nested menus',
							'2. Pay per-seat upgrades for custom fields or higher limits',
							'3. Adapt your workflow to fixed views you cannot rewrite',
							'4. Vote on vendor roadmap threads for missing features',
						].join('\n'),
						afterTitle: 'Customizing workflows in Noura',
						afterPoints: [
							'Toggle built-in Tasks, Projects, Calendar, Voice, and AI per folder.',
							'Write or install WebAssembly plugins in Rust or TypeScript with native desktop UI.',
							'Keep every custom record stored as portable Markdown in your own folder.',
						],
					},
				},
				{
					id: 'open-source-server-and-pricing',
					heading:
						'Transparent pricing, MIT sync server, and zero AI credit meters',
					paragraphs: [
						'ClickUp locks teams into per-user billing that climbs quickly: Core starts at $9 per user per month yearly ($12 regular), Business starts at $17 per user per month yearly ($25 regular, over $2,000 a year for a 10-person team), and top AI tiers run up to $100 per user per month on Max with metered AI credits.',
						'Noura’s desktop app is completely free and MIT open source on macOS, Windows, and Linux. Bring your own API keys or local Ollama models with zero token markups or artificial credit pools.',
						'For multi-device and team collaboration, hosted end-to-end encrypted sync is priced per account rather than per seat: Free ($0/mo, 100 MB, 1 workspace, up to 4 members), Standard ($4/mo yearly, 1 GB, up to 20 members), and Plus ($8/mo yearly, 10 GB or 100 GB at $16/mo yearly, 10 workspaces, up to 20 members). Want full infrastructure ownership? Self-host Noura’s official MIT sync server on SQLite or PostgreSQL for zero license cost.',
					],
				},
				{
					id: 'comparison-table',
					heading: 'Side-by-side comparison: Noura vs. ClickUp',
					paragraphs: [
						'See how Noura stacks up against ClickUp across licensing, speed, extensibility, AI, privacy, and team cost.',
					],
					table: {
						headers: ['Capability', 'Noura', 'ClickUp'],
						rows: [
							[
								'License & openness',
								'MIT open source (Rust desktop app + official sync server)',
								'Proprietary closed-source cloud platform',
							],
							[
								'Performance & offline',
								'Native Rust + egui binary; instant offline access and low RAM',
								'Cloud-heavy web wrapper; loading spinners and higher RAM use',
							],
							[
								'Data storage',
								'Plain Markdown & workspace files in a local folder you own',
								'Proprietary cloud database; vendor-controlled exports',
							],
							[
								'Built-in features',
								'Notes, Tasks, Projects Kanban, Calendar, Dictation, Transcription, AI, MCP',
								'Tasks, Docs, Whiteboards, Chat, Goals, Time Tracking, Dashboards',
							],
							[
								'Extensibility',
								'Modular WebAssembly plugins (Rust or TypeScript SDK) with native UI',
								'Fixed built-in ClickApps plus external webhooks/API integrations',
							],
							[
								'AI & Meeting Notes',
								'Local Meeting Transcription & BYOK / Ollama AI with no markup',
								'Pooled monthly AI credits tied to paid per-seat plans',
							],
							[
								'Privacy & sync',
								'Zero-knowledge E2EE hosted sync (client encrypts before upload)',
								'Cloud storage encrypted by vendor at rest & in transit (not E2EE)',
							],
							[
								'Team pricing',
								'Per account: Free ($0, up to 4), Standard ($4/mo yr, up to 20), Plus ($8/mo yr)',
								'Per user: Core $9/user/mo yr, Business $17/user/mo yr, Max $100/user/mo yr',
							],
							[
								'Self-hosted sync server',
								'Official MIT sync server in Rust (SQLite or PostgreSQL)',
								'None (hosted cloud only)',
							],
							[
								'Platforms',
								'macOS, Windows, Linux (mobile planned)',
								'Web, macOS, Windows, Linux, iOS, Android',
							],
						],
					},
				},
				{
					id: 'tradeoffs-and-try',
					heading: 'Get started on your first project folder in two minutes',
					paragraphs: [
						'ClickUp still fits organizations requiring browser access, mobile apps today, Gantt resource charts, or SAML SSO while Noura progresses through 0.4.x on macOS, Windows, and Linux.',
						'For teams tired of sluggish cloud project suites and per-seat bills, download Noura free, point it at a real project folder, enable Tasks, Projects Kanban, and Calendar, and build only the custom plugins your team needs.',
					],
				},
			],
			takeaways: [
				'MIT open-source ClickUp alternative written in Rust across both desktop app and sync server.',
				'Ships Notes, Tasks, Projects Kanban, Calendar, local Dictation, Transcription, AI, and MCP today.',
				'Build custom ClickUp-style views in Rust or TypeScript WebAssembly with zero per-seat pricing.',
			],
			relatedLinks: [
				{ label: 'Explore Projects', href: '/product/projects/' },
				{ label: 'WebAssembly Plugins SDK', href: '/product/plugins/' },
				{ label: 'Team Projects playbook', href: '/solutions/team-projects/' },
			],
			faqs: [
				{
					question:
						'Is Noura really a free, open-source alternative to ClickUp?',
					answer:
						'Yes. Both the Noura desktop app and the official sync server are released under the MIT license. The desktop app is free forever with no account required, hosted E2EE sync starts free for up to 4 team members, and you can self-host the sync server for $0.',
				},
				{
					question:
						'How fast is Noura compared to ClickUp?',
					answer:
						'ClickUp is a cloud web app wrapped for desktop, so opening views and filtering tasks hits network round-trips and browser memory overhead. Noura is compiled natively in Rust with egui and searches local files directly from disk for instant response times and lower RAM usage.',
				},
				{
					question:
						'What if Noura is missing a ClickUp view or field my team needs?',
					answer:
						'Every major workflow in Noura runs as a WebAssembly plugin on the public Rust and TypeScript SDK. Teams and community developers can build custom trackers, sprint boards, time logs, or views with native desktop widgets right on top of workspace Markdown files.',
				},
				{
					question:
						'Does Noura limit AI features with monthly credit pools like ClickUp?',
					answer:
						'No. Local voice dictation and local meeting transcription run free on your device, and AI chat or Orbs connect directly to your own API keys or local Ollama models without token markups or credit caps.',
				},
				{
					question:
						'Can a 10-person or 20-person team switch from ClickUp without paying per seat?',
					answer:
						'Yes. Noura hosted sync bills per owner account rather than per team seat: Free covers up to 4 members, and Standard ($4/mo yearly) and Plus ($8/mo yearly) include up to 20 members per workspace.',
				},
			],
		},
		fr: {
			slug: 'noura-vs-clickup',
			title:
				'Noura vs ClickUp : l’alternative libre et rapide écrite en Rust',
			metaTitle: 'Noura vs ClickUp : alternative libre écrite en Rust',
			description:
				'Comparez Noura comme alternative libre à ClickUp écrite en Rust : Tâches, Projets, Calendrier, extensions WebAssembly, transcription et serveur MIT.',
			category: 'Comparatif',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: '7 décembre 2026',
			readingTime: '8 min de lecture',
			author: 'L’équipe Noura',
			lead: 'ClickUp veut remplacer tous vos outils dans une lourde application infonuagique facturée par siège. Noura offre l’alternative libre sous licence MIT écrite en Rust avec dossiers Markdown, outils natifs et extensions WebAssembly.',
			heroVisual: {
				src: '/screens/calendar.webp',
				alt: 'L’application Noura affichant le calendrier natif relié aux tâches et notes d’un dossier local',
				caption:
					'Noura réunit Calendrier, Tâches, Projets, Notes, Voix et IA sous forme d’extensions WebAssembly modulaires sur de simples fichiers Markdown.',
				width: 2400,
				height: 1560,
			},
			sections: [
				{
					id: 'open-source-alternative',
					heading:
						'L’alternative libre à ClickUp, sans le vacarme infonuagique',
					paragraphs: [
						'Beaucoup d’équipes se tournent vers ClickUp pour éviter de jongler entre cinq logiciels de notes, de listes de tâches, de tableaux Kanban et de calendriers. ClickUp rassemble ces vues, mais enferme tout dans une plateforme propriétaire à code fermé.',
						'Noura répond au même besoin en changeant les fondations. L’application de bureau et le serveur officiel de synchronisation sont tous deux libres sous licence MIT. Vos documents, tâches, fiches de projet, échéances et transcriptions reposent sous forme de fichiers Markdown ordinaires dans un dossier qui vous appartient.',
						'Aucun fournisseur ne retient la mémoire de votre entreprise, et chaque espace reste léger au lieu d’empiler quarante menus imbriqués.',
					],
				},
				{
					id: 'rust-speed-and-memory',
					heading:
						'Écrit en Rust : vitesse native et mémoire réduite face à ClickUp',
					paragraphs: [
						'ClickUp repose sur une énorme application web emballée pour le bureau. Changer de vue, trier une liste ou ouvrir un document déclenche des échanges réseau et consomme beaucoup de mémoire vive dans le navigateur.',
						'Noura est compilé nativement en Rust avec egui et eframe, accompagné d’un moteur vocal local en Rust et d’un index SQLite plein texte reconstruit depuis vos fichiers. Navigation entre dossiers, recherche instantanée, gestion des tâches et travail hors ligne restent fluides avec bien moins de RAM.',
						'Client comme serveur officiel de synchronisation sont écrits en Rust pour offrir la même réactivité, que vous utilisiez notre hébergement chiffré ou votre propre serveur.',
					],
					figure: {
						src: '/blog/apps/clickup.webp',
						alt: 'Espace ClickUp montrant espaces, canaux et liste de tâches groupées par statut avec vues Liste, Tableau et Gantt',
						caption:
							'ClickUp affichant espaces, canaux de discussion et messages directs à côté d’une liste de tâches avec responsables, étiquettes, priorités et onglets Tableau et Gantt.',
						width: 1920,
						height: 1280,
					},
				},
				{
					id: 'what-noura-ships',
					heading:
						'Ce que Noura offre déjà dès l’installation',
					paragraphs: [
						'Pas besoin de passer la semaine à configurer des intégrations pour travailler : Noura arrive prêt à servir dès le premier dossier ouvert :',
					],
					bullets: [
						'Notes Markdown WYSIWYG et dossiers locaux : Écrivez en Markdown riche à côté de vos PDF et fichiers ordinaires, avec suivi dans Git ou ouverture dans VS Code à tout moment.',
						'Tâches et Projets : Suivez listes de tâches, priorités, échéances, filtres, fiches de projet et tableaux Kanban appuyés directement sur vos fichiers.',
						'Calendrier : Passez librement entre les vues mensuelle, hebdomadaire et quotidienne liées à vos notes et échéances.',
						'Dictée vocale et transcription de réunions : Captez microphone et audio système directement sur votre ordinateur et enregistrez des transcriptions Markdown consultables sans rien envoyer au nuage.',
						'Chat IA, Orbs et MCP : Utilisez Ollama hors ligne ou vos propres clés API dans le trousseau du système, automatisez vos synthèses avec Orbs et branchez Claude Desktop ou Cursor via noura-mcp.',
					],
					figure: {
						src: '/screens/tasks.webp',
						alt: 'L’extension Tâches de Noura affichant tâches, statuts et priorités dans un espace de travail local',
						caption:
							'L’extension Tâches offre une interface native rapide directement branchée sur les fichiers Markdown de votre dossier.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'build-any-clickup-feature',
					heading:
						'Tout est extension : construisez n’importe quelle fonction de ClickUp dans Noura',
					paragraphs: [
						'ClickUp impose des centaines de modules figés qui alourdissent l’interface, tout en vous bloquant dès qu’il manque un champ ou une vue propre à votre équipe.',
						'Noura prend le parti inverse. Son noyau Rust ne garde que les fichiers, l’éditeur Markdown, la recherche et la parole locale. Tâches, Projets, Calendrier, IA, Dictée et Transcription sont de véritables extensions WebAssembly exécutées dans Wasmtime sur le même SDK public Rust et TypeScript.',
						'Gardez un dossier épuré avec seulement les outils utiles aujourd’hui, puis ajoutez ou codez n’importe quelle vue de style ClickUp (suivi de sprints, feuilles de temps, formulaires internes, tableaux CRM ou rapports) avec de vrais composants natifs posés sur vos fichiers Markdown.',
					],
					example: {
						beforeTitle: 'Adapter ses flux dans ClickUp',
						beforeCode: [
							'1. Activer des ClickApps globaux dans des menus surchargés',
							'2. Payer plus cher par siège pour débloquer champs et limites',
							'3. Subir des vues imposées qu’on ne peut pas reprogrammer',
							'4. Attendre la feuille de route de l’éditeur',
						].join('\n'),
						afterTitle: 'Adapter ses flux dans Noura',
						afterPoints: [
							'Activez Tâches, Projets, Calendrier, Voix et IA dossier par dossier.',
							'Créez ou installez des extensions WebAssembly en Rust ou TypeScript avec interface native.',
							'Conservez chaque enregistrement sous forme de Markdown portable dans votre dossier.',
						],
					},
				},
				{
					id: 'open-source-server-and-pricing',
					heading:
						'Tarifs transparents, serveur MIT auto-hébergeable et zéro compteur IA',
					paragraphs: [
						'ClickUp facture par utilisateur et la note grimpe vite en équipe : Core démarre à 9 $/utilisateur/mois annuel (12 $ tarif courant), Business monte à 17 $/utilisateur/mois annuel (25 $ courant, plus de 2 000 $ par an pour 10 personnes), et la formule Max grimpe à 100 $/utilisateur/mois avec des quotas mensuels de crédits IA.',
						'L’application de bureau Noura est entièrement gratuite et libre sous licence MIT sur macOS, Windows et Linux. Vos clés API ou modèles Ollama tournent sans marge ni compteur de crédits.',
						'Pour collaborer ou synchroniser plusieurs appareils, notre synchronisation chiffrée de bout en bout est facturée par compte plutôt que par siège : Gratuit (0 $/mois, 100 Mo, 1 espace, jusqu’à 4 membres), Standard (4 $/mois annuel, 1 Go, jusqu’à 20 membres) et Plus (8 $/mois annuel, 10 Go ou 100 Go à 16 $/mois annuel, 10 espaces, jusqu’à 20 membres). Et le serveur officiel MIT s’auto-héberge gratuitement sur SQLite ou PostgreSQL.',
					],
				},
				{
					id: 'comparison-table',
					heading: 'Comparatif côte à côte : Noura vs ClickUp',
					paragraphs: [
						'Voici comment Noura se compare à ClickUp sur la licence, la vitesse, l’extensibilité, l’IA, la confidentialité et le coût en équipe.',
					],
					table: {
						headers: ['Critère', 'Noura', 'ClickUp'],
						rows: [
							[
								'Licence et transparence',
								'Libre sous licence MIT (client Rust + serveur officiel)',
								'Plateforme infonuagique propriétaire à code fermé',
							],
							[
								'Performances et hors ligne',
								'Binaire natif Rust + egui ; accès hors ligne instantané et faible RAM',
								'Application web lourde ; temps de chargement et forte mémoire vive',
							],
							[
								'Stockage des données',
								'Fichiers Markdown et ordinaires dans un dossier local à vous',
								'Base de données infonuagique propriétaire',
							],
							[
								'Fonctions intégrées',
								'Notes, Tâches, Projets Kanban, Calendrier, Dictée, Transcription, IA, MCP',
								'Tâches, Docs, Tableaux blancs, Chat, Objectifs, Temps, Tableaux de bord',
							],
							[
								'Extensibilité',
								'Extensions WebAssembly modulaires (SDK Rust ou TypeScript) avec vue native',
								'ClickApps imposés et intégrations API externes',
							],
							[
								'IA et notes de réunion',
								'Transcription locale gratuite et IA (vos clés ou Ollama) sans marge',
								'Crédits IA mensuels plafonnés liés aux forfaits payants par siège',
							],
							[
								'Confidentialité',
								'Synchronisation chiffrée de bout en bout (client chiffre avant envoi)',
								'Chiffrement géré côté fournisseur (pas de chiffrement de bout en bout)',
							],
							[
								'Tarifs en équipe',
								'Par compte : Gratuit (0 $, 4 membres), Standard (4 $/mois an, 20), Plus (8 $/mois an)',
								'Par utilisateur : Core 9 $/mois an, Business 17 $/mois an, Max 100 $/mois an',
							],
							[
								'Serveur de synchro libre',
								'Serveur officiel MIT en Rust (SQLite ou PostgreSQL)',
								'Aucun (nuage hébergé uniquement)',
							],
							[
								'Plateformes',
								'macOS, Windows, Linux (mobile prévu)',
								'Web, macOS, Windows, Linux, iOS, Android',
							],
						],
					},
				},
				{
					id: 'tradeoffs-and-try',
					heading: 'Démarrer sur un premier dossier projet en deux minutes',
					paragraphs: [
						'ClickUp garde l’avantage si votre équipe exige un accès navigateur universel, des applications mobiles dès maintenant, des diagrammes de Gantt avancés ou le SSO SAML pendant que Noura poursuit sa phase 0.4.x sur macOS, Windows et Linux.',
						'Pour remplacer la lourdeur infonuagique et les factures par siège par la vitesse de Rust, téléchargez Noura gratuitement, ouvrez un dossier projet et activez Tâches, Projets Kanban et Calendrier en quelques secondes.',
					],
				},
			],
			takeaways: [
				'Alternative libre sous licence MIT à ClickUp écrite en Rust côté client et serveur.',
				'Réunit Notes, Tâches, Projets Kanban, Calendrier, Dictée, Transcription, IA et MCP dès aujourd’hui.',
				'Ajoutez vos propres vues façon ClickUp en Rust ou TypeScript WebAssembly sans frais par siège.',
			],
			relatedLinks: [
				{ label: 'Découvrir Projets', href: '/fr/product/projects/' },
				{ label: 'Extensions WebAssembly', href: '/fr/product/plugins/' },
				{ label: 'Projets d’équipe', href: '/fr/solutions/team-projects/' },
			],
			faqs: [
				{
					question:
						'Noura est-il vraiment une alternative gratuite et libre à ClickUp ?',
					answer:
						'Oui. L’application de bureau et le serveur officiel de synchronisation sont publiés sous licence MIT. L’application reste gratuite sans compte, la synchronisation chiffrée inclut jusqu’à 4 membres gratuitement et le serveur officiel s’auto-héberge pour 0 $.',
				},
				{
					question:
						'Quelle différence de vitesse entre Noura et ClickUp ?',
					answer:
						'ClickUp emballant une application web infonuagique, l’affichage des listes et documents dépend du réseau et d’un moteur navigateur gourmand. Compilé nativement en Rust avec egui, Noura lit et cherche directement sur votre disque avec une mémoire réduite.',
				},
				{
					question:
						'Que faire si Noura ne propose pas encore une vue précise de ClickUp ?',
					answer:
						'Chaque outil majeur de Noura fonctionne comme une extension WebAssembly sur le SDK public Rust et TypeScript. Vous ou la communauté pouvez créer des suivis de sprint, journaux de temps ou vues personnalisées avec interface native sur vos propres fichiers Markdown.',
				},
				{
					question:
						'Noura limite-t-il l’IA par crédits mensuels comme ClickUp ?',
					answer:
						'Non. Dictée vocale et transcription de réunions tournent gratuitement sur votre appareil, et le chat IA comme les Orbs utilisent vos clés API ou Ollama local sans marge ni compteur de crédits.',
				},
				{
					question:
						'Une équipe de 10 ou 20 personnes peut-elle quitter ClickUp sans payer par siège ?',
					answer:
						'Oui. Noura facture par compte propriétaire plutôt que par utilisateur : le forfait Gratuit couvre jusqu’à 4 membres, et Standard (4 $/mois annuel) comme Plus (8 $/mois annuel) couvrent jusqu’à 20 membres par espace.',
				},
			],
		},
	},
	'noura-for-linux': {
		en: {
			slug: 'noura-for-linux',
			title:
				'Why We Built an Open-Source Notes, Tasks, and Calendar App for Linux',
			metaTitle: 'Open-Source Notes, Tasks & Calendar for Linux | Noura',
			description:
				'Discover why Noura was built on Linux: plain Markdown folders, free native Tasks and Calendar in fast Rust, MIT licensing, and cross-device E2EE sync.',
			category: 'Story',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: 'December 7, 2026',
			readingTime: '7 min read',
			author: 'Noura Team',
			lead: 'Linux has great text editors and terminals, yet finding one free, MIT open-source app with plain Markdown folders, native Tasks, and a real Calendar felt impossible. Noura was born on Linux to fix that gap across Linux, macOS, Windows, and future mobile.',
			heroVisual: {
				src: '/screens/files.webp',
				alt: 'Noura desktop app running from a plain local folder of Markdown files beside workspace notes',
				caption:
					'Noura treats a normal Linux directory as your workspace so notes, tasks, projects, and calendar stay open and portable.',
				width: 2400,
				height: 1560,
			},
			sections: [
				{
					id: 'linux-origin',
					heading: 'Why Linux needed a folder-first, all-in-one workspace',
					paragraphs: [
						'Noura started from a straightforward frustration while working daily on Linux: I wanted Obsidian’s folder of plain Markdown files combined with real built-in tasks and a calendar, under an open-source license, with clean sync across my Linux workstation, Mac, and phone.',
						'On Linux, every existing option left an awkward gap. Obsidian gives you clean Markdown files, yet the app and sync backend are closed source and managing tasks or calendars requires a fragile pile of community plugins. Other tools store notes inside SQLite tables rather than transparent files, run inside heavy Electron shells, or force an outliner model.',
						'Meanwhile, a fast, free, native Linux task and calendar experience integrated right beside Markdown notes simply did not exist. That missing piece became the blueprint for Noura.',
					],
				},
				{
					id: 'built-the-linux-way',
					heading: 'Built the Linux way: native Rust, MIT code, and plain files',
					paragraphs: [
						'Linux users care about what runs on their hardware and what touches their files. Noura compiles to a native Rust binary rendered with egui and eframe, keeping startup snappy and RAM usage far lower than browser-wrapped workspaces.',
						'Every note, task, project brief, calendar entry, and meeting transcript lives inside a normal directory on disk. Edit any Markdown file in Neovim, Helix, Emacs, or VS Code while Noura reloads external changes safely and keeps unchanged files byte-for-byte identical. Delete every index.sqlite cache file at any time and Noura rebuilds the index straight from disk.',
						'Even the workflow modules (Tasks, Projects Kanban, Calendar, Dictation, Meeting Transcription, AI, and MCP) are modular WebAssembly plugins on an MIT-licensed SDK you can inspect, disable per folder, or extend in Rust and TypeScript.',
					],
					figure: {
						src: '/screens/calendar.webp',
						alt: 'Noura native Calendar and Tasks grid synced from plain Markdown files on desktop',
						caption:
							'Noura ships a free, native Calendar and Tasks interface on Linux without relying on proprietary cloud lock-in.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'free-tasks-calendar-sync',
					heading: 'Free tasks and calendar on Linux, with MIT sync across devices',
					paragraphs: [
						'Getting a clean workflow on Linux should not cost a subscription just to look at a weekly calendar or track personal tasks. Everything inside the Noura desktop app (Markdown editor, Tasks, Projects, Calendar, local Dictation, local Meeting Transcription, BYOK/Ollama AI, and noura-mcp) is free forever under the MIT license.',
						'When you want to move seamlessly between a Linux desktop, a Mac laptop, and other devices, Noura includes a Free hosted end-to-end encrypted sync tier (100 MB, 1 workspace, unlimited devices, up to 4 members). Standard ($4/mo yearly) and Plus ($8/mo yearly) add larger encrypted quotas.',
						'Prefer running sync on your own Linux server or homelab? The official MIT sync server compiles in Rust and runs on SQLite or PostgreSQL at zero software license cost.',
					],
					example: {
						beforeTitle: 'Typical Linux workaround stack',
						beforeCode: [
							'Notes: closed-source Obsidian or Electron outliner',
							'Tasks: emoji markers + Tasks/Dataview query blocks',
							'Calendar: separate Thunderbird/GNOME calendar app',
							'Sync: closed paid add-on or manual Syncthing conflicts',
						].join('\n'),
						afterTitle: 'Running Noura on Linux',
						afterPoints: [
							'One native Rust + MIT binary for Markdown, Tasks, Projects, Calendar, and AI.',
							'Plain files on disk compatible with Neovim, Helix, rsync, and Git.',
							'Free 100 MB E2EE sync across unlimited devices, or self-hosted MIT server.',
						],
					},
				},
				{
					id: 'linux-comparison',
					heading: 'Noura on Linux vs. the usual Linux patchwork',
					paragraphs: [
						'Here is how Noura compares against stitching separate tools together on a Linux desktop.',
					],
					table: {
						headers: ['Capability', 'Noura on Linux', 'Usual Linux patchwork'],
						rows: [
							[
								'License',
								'MIT open source (desktop app + official sync server)',
								'Mixed; popular vaults often closed source',
							],
							[
								'Runtime & memory',
								'Native Rust + egui binary; low RAM and fast cold start',
								'Multiple Electron windows + background services',
							],
							[
								'Tasks & Calendar',
								'Free built-in Tasks Kanban, Projects & Calendar plugins',
								'Separate desktop apps or fragile Markdown query blocks',
							],
							[
								'File ownership',
								'Plain Markdown & workspace files in a normal folder',
								'Split across SQLite databases, ICS calendars, and vaults',
							],
							[
								'Cross-device sync',
								'Free 100 MB E2EE hosted tier or self-hosted MIT Rust server',
								'Paid proprietary sync or conflict-prone file mirrors',
							],
							[
								'Voice & AI',
								'On-device speech-to-text, local Ollama, BYOK, built-in MCP',
								'Separate scripts or cloud-only wrappers',
							],
						],
					},
				},
				{
					id: 'linux-quickstart',
					heading: 'Get started on Linux in two minutes',
					paragraphs: [
						'Download the native Linux package (or build straight from the MIT repository with Rust and wasm32-wasip2), point Noura at any Markdown folder in your home directory, toggle Tasks, Projects, and Calendar in Settings > Plugins, and connect another machine with Free E2EE sync or your own sync server. Mobile clients are actively planned on the roadmap alongside our core Rust workspace engine.',
					],
				},
			],
			takeaways: [
				'Created on Linux to pair plain Markdown folders with free native Tasks and Calendar.',
				'Compiled natively in Rust with MIT open-source code from desktop app to sync server.',
				'Syncs across Linux, macOS, and Windows free up to 100 MB, or self-hosts on SQLite/PostgreSQL.',
			],
			relatedLinks: [
				{ label: 'Noura for Linux guide', href: '/solutions/linux/' },
				{ label: 'Explore Calendar', href: '/product/calendar/' },
				{ label: 'Self-hosting & pricing', href: '/pricing/' },
			],
			faqs: [
				{
					question: 'Is the entire Noura app open source on Linux?',
					answer:
						'Yes. The Rust desktop client, workspace format crates, first-party WebAssembly plugins, SDKs, and official sync server are all MIT licensed on GitHub.',
				},
				{
					question: 'Are Tasks and Calendar completely free on Linux?',
					answer:
						'Yes. Markdown notes, Tasks, Projects, Calendar, local voice dictation, local meeting transcription, Ollama AI, and the MCP server are 100% free in the desktop app.',
				},
				{
					question: 'Can I sync between my Linux PC, Mac, and future mobile devices?',
					answer:
						'Yes. Today Noura syncs cleanly across Linux, macOS, and Windows using our Free 100 MB E2EE plan, paid Standard/Plus plans, or your self-hosted MIT sync server, with mobile clients on the roadmap.',
				},
				{
					question: 'Can I keep using Neovim, Vim, or Git on the same folder?',
					answer:
						'Yes. Noura treats disk files as canonical truth, watches filesystem updates safely, and keeps unchanged Markdown files byte-for-byte identical.',
				},
				{
					question: 'Can I self-host Noura sync on my Linux homelab or VPS?',
					answer:
						'Yes. Run our MIT sync-server crate against SQLite for single-box setups or PostgreSQL for larger deployments, storing ciphertext only.',
				},
			],
		},
		fr: {
			slug: 'noura-for-linux',
			title:
				'Pourquoi nous avons créé un espace Markdown, tâches et calendrier libre pour Linux',
			metaTitle: 'Notes, tâches et calendrier libres pour Linux | Noura',
			description:
				'Découvrez pourquoi Noura est né sur Linux : dossiers Markdown simples, tâches et calendrier gratuits en Rust natif, licence MIT et synchro chiffrée.',
			category: 'Genèse',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: '7 décembre 2026',
			readingTime: '7 min de lecture',
			author: 'L’équipe Noura',
			lead: 'Linux offre d’excellents éditeurs de texte, mais manquait d’un outil libre sous licence MIT réunissant dossiers Markdown, tâches et vrai calendrier gratuits. Noura est né sur Linux pour relier Linux, macOS, Windows et bientôt le mobile sans enfermement.',
			heroVisual: {
				src: '/screens/files.webp',
				alt: 'L’application Noura ouverte sur un dossier Linux de fichiers Markdown simples',
				caption:
					'Noura travaille directement sur un répertoire Linux ordinaire où notes, tâches, projets et calendrier restent lisibles partout.',
				width: 2400,
				height: 1560,
			},
			sections: [
				{
					id: 'linux-origin',
					heading: 'Pourquoi Linux manquait d’un vrai tout-en-un par dossiers',
					paragraphs: [
						'Noura vient d’un manque très concret vécu au quotidien sur Linux : vouloir la simplicité d’un dossier de fichiers Markdown façon Obsidian, combinée à de vraies vues Tâches et Calendrier libres sous licence ouverte et synchronisées entre poste Linux, Mac et téléphone.',
						'Sur Linux, les solutions existantes laissaient toujours un vide. Obsidian garde de bons fichiers Markdown, mais son code et sa synchronisation restent fermés et exigent des modules fragiles pour les tâches. D’autres logiciels enferment les notes dans SQLite, tournent dans de lourds navigateurs Electron ou dissocient agenda et notes.',
						'Un logiciel natif, gratuit et libre offrant notes Markdown, tâches et calendrier au même endroit sur Linux manquait tout simplement à l’appel. Noura a été bâti pour combler ce vide.',
					],
				},
				{
					id: 'built-the-linux-way',
					heading: 'Conçu à la manière Linux : Rust natif, licence MIT et fichiers clairs',
					paragraphs: [
						'Sous Linux, on aime savoir ce qui tourne sur sa machine. Noura compile en binaire natif Rust avec egui et eframe : lancement rapide, recherche immédiate et empreinte mémoire nettement plus faible qu’une application Electron.',
						'Notes, tâches, fiches de projet, entrées d’agenda et transcriptions reposent sous forme de fichiers Markdown standards sur votre disque. Éditez n’importe quelle note dans Neovim, Helix, Emacs ou VS Code pendant que Noura suit le disque et laisse les notes inchangées identiques octet pour octet. Supprimez index.sqlite à tout moment : tout se reconstruit depuis vos fichiers.',
						'Tâches, Projets Kanban, Calendrier, Dictée vocale, Transcription, IA et serveur MCP sont assemblés en extensions WebAssembly sur un SDK libre sous licence MIT.',
					],
					figure: {
						src: '/screens/calendar.webp',
						alt: 'Le calendrier et les tâches natifs de Noura synchronisés sur des fichiers Markdown',
						caption:
							'Noura intègre gratuitement Calendrier et Tâches natifs sur Linux sans vous enfermer dans un nuage propriétaire.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'free-tasks-calendar-sync',
					heading: 'Tâches et calendrier gratuits sur Linux, synchro libre multi-appareils',
					paragraphs: [
						'Suivre ses tâches et son horaire hebdomadaire sur Linux ne devrait jamais demander un abonnement payant. Toute l’application de bureau Noura (notes Markdown, Tâches, Projets, Calendrier, dictée et transcription locales, IA par clés API ou Ollama et noura-mcp) est gratuite à vie sous licence MIT.',
						'Pour garder vos postes Linux, Mac et Windows synchronisés, Noura offre un forfait Gratuit de synchronisation chiffrée de bout en bout (100 Mo, 1 espace, appareils illimités, jusqu’à 4 membres), ou les forfaits Standard (4 $/mois annuel) et Plus (8 $/mois annuel).',
						'Vous préférez tout héberger sur votre propre serveur Linux ? Le serveur officiel MIT compilé en Rust tourne sur SQLite ou PostgreSQL pour 0 $ de licence.',
					],
					example: {
						beforeTitle: 'Bricolage habituel sur Linux',
						beforeCode: [
							'Notes : coffre fermé Obsidian ou éditeur Electron',
							'Tâches : émojis dans le texte + blocs de requêtes',
							'Calendrier : application séparée hors des notes',
							'Synchro : abonnement fermé ou conflits manuels',
						].join('\n'),
						afterTitle: 'Avec Noura sur Linux',
						afterPoints: [
							'Un binaire natif Rust + MIT pour Markdown, Tâches, Projets, Calendrier et IA.',
							'Fichiers standards compatibles avec Neovim, Helix, rsync et Git.',
							'Synchro chiffrée gratuite (100 Mo, appareils illimités) ou serveur MIT auto-hébergé.',
						],
					},
				},
				{
					id: 'linux-comparison',
					heading: 'Noura sur Linux face au bricolage d’outils séparés',
					paragraphs: [
						'Voici comment Noura remplace l’assemblage d’applications disparates sur un poste Linux.',
					],
					table: {
						headers: ['Critère', 'Noura sur Linux', 'Bricolage habituel'],
						rows: [
							[
								'Licence',
								'Libre MIT (application de bureau et serveur de synchro)',
								'Mélange d’outils dont le cœur reste parfois fermé',
							],
							[
								'Mémoire et rapidité',
								'Binaire natif Rust + egui ; lancement vif et faible RAM',
								'Plusieurs fenêtres Electron et démons séparés',
							],
							[
								'Tâches et calendrier',
								'Extensions gratuites Tâches Kanban, Projets et Calendrier intégrées',
								'Logiciels déconnectés ou requêtes fragiles en Markdown',
							],
							[
								'Propriété des fichiers',
								'Simples fichiers Markdown dans un dossier ordinaire',
								'Données dispersées entre bases SQLite et calendriers ICS',
							],
							[
								'Synchro multi-appareils',
								'Forfait Gratuit chiffré (100 Mo) ou serveur MIT auto-hébergé',
								'Synchro payante fermée ou miroirs avec conflits',
							],
							[
								'Voix et IA',
								'Parole locale, Ollama hors ligne, vos clés API et MCP intégré',
								'Scripts séparés ou services infonuagiques',
							],
						],
					},
				},
				{
					id: 'linux-quickstart',
					heading: 'Démarrer sur Linux en deux minutes',
					paragraphs: [
						'Téléchargez le paquet Linux (ou compilez les sources MIT avec Rust et wasm32-wasip2), ouvrez un dossier Markdown de votre répertoire personnel, activez Tâches, Projets et Calendrier dans Réglages > Extensions et reliez un second appareil via la synchro Gratuite ou votre propre serveur. Les clients mobiles sont prévus sur la feuille de route.',
					],
				},
			],
			takeaways: [
				'Né sur Linux pour unir dossiers Markdown, tâches et calendrier gratuits dans un seul outil.',
				'Compilé nativement en Rust sous licence MIT de l’application jusqu’au serveur.',
				'Synchronise Linux, macOS et Windows gratuitement (100 Mo) ou en auto-hébergement.',
			],
			relatedLinks: [
				{ label: 'Guide Utilisateurs Linux', href: '/fr/solutions/linux/' },
				{ label: 'Découvrir Calendrier', href: '/fr/product/calendar/' },
				{ label: 'Tarifs et auto-hébergement', href: '/fr/pricing/' },
			],
			faqs: [
				{
					question: 'Tout Noura est-il libre sous licence MIT sur Linux ?',
					answer:
						'Oui. Le client Rust, le format de fichiers, les extensions officielles, les SDK et le serveur officiel de synchronisation sont tous publiés sous licence MIT sur GitHub.',
				},
				{
					question: 'Tâches et Calendrier sont-ils gratuits sur Linux ?',
					answer:
						'Oui. Éditeur Markdown, Tâches, Projets, Calendrier, dictée vocale et transcription locales, Ollama et serveur MCP sont gratuits dans l’application.',
				},
				{
					question:
						'Puis-je synchroniser mon PC Linux, mon Mac et bientôt mon téléphone ?',
					answer:
						'Oui. Noura synchronise aujourd’hui Linux, macOS et Windows via notre forfait Gratuit chiffré (100 Mo), Standard/Plus ou votre serveur MIT, et prépare ses versions mobiles.',
				},
				{
					question: 'Puis-je continuer d’éditer mes notes avec Neovim ou Git ?',
					answer:
						'Oui. Les fichiers sur disque restent la source de vérité ; Noura recharge les changements externes et laisse les notes intactes identiques octet pour octet.',
				},
				{
					question: 'Puis-je auto-héberger le serveur sur mon VPS ou homelab Linux ?',
					answer:
						'Oui. Le serveur sync-server MIT tourne avec SQLite sur un poste simple ou PostgreSQL en déploiement plus large, sans jamais stocker de texte en clair.',
				},
			],
		},
	},
};
