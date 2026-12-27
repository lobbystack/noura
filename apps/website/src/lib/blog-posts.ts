import type { Locale } from '$lib/i18n';
import { post as bestJoplinAlternativesPost } from './blog-posts/best-joplin-alternatives';
import { post as bestLogseqAlternativesPost } from './blog-posts/best-logseq-alternatives';
import { post as bestNotionAlternativesPost } from './blog-posts/best-notion-alternatives';
import { post as bestObsidianAlternativesPost } from './blog-posts/best-obsidian-alternatives';
import { post as bestTriliumAlternativesPost } from './blog-posts/best-trilium-notes-alternatives';
import { post as mcpPost } from './blog-posts/connect-claude-cursor-local-llms-to-markdown-via-mcp';
import { post as meetingTranscriptionPost } from './blog-posts/free-offline-meeting-transcription-macos-windows-linux';
import { post as notionVsTriliumPost } from './blog-posts/notion-vs-trilium';
import { post as nouraVsAffinePost } from './blog-posts/noura-vs-affine';
import { post as nouraVsAnytypePost } from './blog-posts/noura-vs-anytype';
import { post as nouraVsAppflowyPost } from './blog-posts/noura-vs-appflowy';
import { post as nouraVsAppleNotesPost } from './blog-posts/noura-vs-apple-notes';
import { post as nouraVsBearPost } from './blog-posts/noura-vs-bear';
import { post as nouraVsCapacitiesPost } from './blog-posts/noura-vs-capacities';
import { post as nouraVsCraftPost } from './blog-posts/noura-vs-craft';
import { post as nouraVsEvernotePost } from './blog-posts/noura-vs-evernote';
import { post as nouraVsJoplinPost } from './blog-posts/noura-vs-joplin';
import { post as nouraVsLogseqPost } from './blog-posts/noura-vs-logseq';
import { post as nouraVsNotesnookPost } from './blog-posts/noura-vs-notesnook';
import { post as nouraVsOnenotePost } from './blog-posts/noura-vs-onenote';
import { post as nouraVsStandardNotesPost } from './blog-posts/noura-vs-standard-notes';
import { post as nouraVsTriliumPost } from './blog-posts/noura-vs-trilium';
import { post as nouraVsTyporaPost } from './blog-posts/noura-vs-typora';
import { post as nouraVsUpnotePost } from './blog-posts/noura-vs-upnote';
import { post as obsidianVsTriliumPost } from './blog-posts/obsidian-vs-trilium';
import { post as rustRewritePost } from './blog-posts/rewriting-from-typescript-and-tauri-to-rust-and-egui';
import { post as ruleOfTwoPost } from './blog-posts/sandboxing-ai-agents-with-the-rule-of-two';
import { post as selfHostSyncPost } from './blog-posts/self-host-end-to-end-encrypted-markdown-sync';
import { post as sqliteCachePost } from './blog-posts/sqlite-is-a-disposable-cache-not-our-database';
import { post as teamCostsPost } from './blog-posts/what-a-10-person-team-pays-for-notes-tasks-ai-meetings-2026';
import { post as wasmPluginPost } from './blog-posts/why-every-feature-is-a-webassembly-plugin';

export const blogSlugs = [
	'noura-vs-evernote',
	'noura-vs-onenote',
	'noura-vs-apple-notes',
	'noura-vs-anytype',
	'noura-vs-capacities',
	'noura-vs-bear',
	'noura-vs-typora',
	'noura-vs-affine',
	'noura-vs-appflowy',
	'noura-vs-upnote',
	'noura-vs-notesnook',
	'noura-vs-standard-notes',
	'noura-vs-craft',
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
	diagram?: BlogFigure;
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
	es: {
		title: 'Blog | Noura',
		description:
			'Comparativas de productos, notas de arquitectura local y guías de trabajo del equipo de Noura.',
		heading: ['Notas sobre cómo crear', 'un espacio abierto.'],
		intro:
			'Notas de arquitectura, comparativas honestas y ensayos sobre ser dueño de tus archivos.',
		readArticle: 'Leer artículo',
		ctaHeading: ['Empieza con una carpeta.', 'Controla tu flujo de trabajo.'],
		ctaBody:
			'Descarga Noura gratis para macOS, Windows o Linux. No se requiere cuenta en local.',
		ctaDownload: 'Descargar Noura',
		ctaPricing: 'Ver precios',
	},
};

export const blogPosts: Record<BlogSlug, Record<Locale, BlogPost>> = {
	'noura-vs-evernote': nouraVsEvernotePost,
	'noura-vs-onenote': nouraVsOnenotePost,
	'noura-vs-apple-notes': nouraVsAppleNotesPost,
	'noura-vs-anytype': nouraVsAnytypePost,
	'noura-vs-capacities': nouraVsCapacitiesPost,
	'noura-vs-bear': nouraVsBearPost,
	'noura-vs-typora': nouraVsTyporaPost,
	'noura-vs-affine': nouraVsAffinePost,
	'noura-vs-appflowy': nouraVsAppflowyPost,
	'noura-vs-upnote': nouraVsUpnotePost,
	'noura-vs-notesnook': nouraVsNotesnookPost,
	'noura-vs-standard-notes': nouraVsStandardNotesPost,
	'noura-vs-craft': nouraVsCraftPost,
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
				src: '/blog/interoperable-context-needs-more-than-local-notes.webp',
				alt: 'A workspace folder showing notes.md, tasks.md, calendar.md, and orb.md as plain Markdown files with YAML frontmatter',
				caption:
					'In Noura, notes, tasks, calendar items, and Orbs sit together as plain Markdown files inside one folder on your computer.',
				width: 1200,
				height: 630,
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
					diagram: {
						src: '/blog/diagrams/interoperable-context-silos-en.webp',
						alt: 'Comparison of local notes beside five cloud silos versus one local Markdown folder holding notes, tasks, projects, calendar, transcripts, and AI memory',
						caption: 'Keeping notes on disk helps, but agents only see the full picture when tasks, calendar entries, transcripts, and AI memory live in the same folder.',
						width: 1840,
						height: 860,
					},
				},
				{
					id: 'whole-workspace-in-one-folder',
					heading: 'Putting the whole workspace in one folder',
					paragraphs: [
						'That gap is why we are making Noura. Noura is an open-source, MIT-licensed desktop workspace where everything stays as ordinary Markdown and plain files inside one folder on your computer. Open any folder and start writing notes in the Markdown editor right away.',
						'Beyond files, search, and the editor, everything in Noura is a WebAssembly plugin you can turn on per folder. Eight built-in plugins ship today: Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs. Anyone can write new plugins with the SDK, or have an Orb help build one, for whatever else a personal setup or company needs.',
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
				src: '/blog/interoperable-context-needs-more-than-local-notes.webp',
				alt: 'Un dossier workspace réunissant notes.md, tasks.md, calendar.md et orb.md en Markdown ordinaire avec en-tête YAML',
				caption:
					'Dans Noura, notes, tâches, calendrier et Orbs cohabitent comme fichiers Markdown ordinaires dans un seul dossier sur votre ordinateur.',
				width: 1200,
				height: 630,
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
					diagram: {
						src: '/blog/diagrams/interoperable-context-silos-fr.webp',
						alt: 'Comparatif entre des notes locales entourées de cinq silos en ligne et un seul dossier Markdown réunissant notes, tâches, projets, calendrier, transcriptions et mémoire IA',
						caption: 'Garder ses notes sur disque aide déjà, mais un agent ne voit tout votre travail que si tâches, calendrier, transcriptions et mémoire IA partagent le même dossier.',
						width: 1840,
						height: 860,
					},
				},
				{
					id: 'whole-workspace-in-one-folder',
					heading: 'Réunir tout l’espace de travail dans un seul dossier',
					paragraphs: [
						'C’est pour combler cet écart que nous faisons Noura. Noura est un espace de travail de bureau libre sous licence MIT où tout reste sous forme de fichiers Markdown et de fichiers ordinaires dans un seul dossier sur votre ordinateur. Ouvrez n’importe quel dossier et commencez tout de suite à écrire dans l’éditeur Markdown.',
						'Au-delà des fichiers, de la recherche et de l’éditeur, tout dans Noura fonctionne sous forme d’extensions WebAssembly activables dossier par dossier. Huit extensions intégrées sont incluses aujourd’hui : Tâches, Projets, Calendrier, Graphe, Dictée, Transcription de réunions, Chat et Orbs. N’importe qui peut en créer d’autres avec le SDK, ou demander à un Orb d’aider à en bâtir une selon ses besoins personnels ou ceux de son entreprise.',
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
		es: {
			slug: 'interoperable-context-needs-more-than-local-notes',
			title: 'El contexto interoperable exige más que notas locales',
			metaTitle: 'El contexto interoperable exige más que notas locales | Noura',
			description:
				'OpenAI, Notion, Microsoft y NVIDIA pidieron contexto interoperable, y Obsidian respondió con archivos locales. Todo tu espacio cabe en una sola carpeta.',
			category: 'Opinión',
			publishedAt: '2026-12-19',
			updatedAt: '2026-12-19',
			publishedLabel: '19 de diciembre de 2026',
			readingTime: '5 min de lectura',
			author: 'Equipo de Noura',
			lead: 'En diciembre de 2026 se publicaron dos cartas abiertas tituladas Interoperable Context con un día de diferencia. El 7 de diciembre, OpenAI, Notion, Microsoft y NVIDIA pidieron contexto portátil entre herramientas de IA. El 8 de diciembre, el CEO de Obsidian, Steph Ango, publicó interoperable.md para señalar que las API entre nubes de terceros son acceso con permiso, y que la interoperabilidad real vive en archivos dentro de tu disco. Coincidimos con interoperable.md, y creemos que ese mismo principio tiene que abarcar el resto de tu espacio de trabajo.',
			heroVisual: {
				src: '/blog/interoperable-context-needs-more-than-local-notes.webp',
				alt: 'Una carpeta de trabajo con notes.md, tasks.md, calendar.md y orb.md como archivos Markdown simples con encabezado YAML',
				caption:
					'En Noura, notas, tareas, eventos de calendario y Orbs conviven como archivos Markdown comunes dentro de una sola carpeta en tu computadora.',
				width: 1200,
				height: 630,
			},
			sections: [
				{
					id: 'the-catch-in-the-first-letter',
					heading: 'La letra chica de la primera carta',
					paragraphs: [
						'Al comienzo de interoperable-context.org, los autores definen qué significa el contexto para un agente de IA: "nuestros hábitos y preferencias, las fuentes en las que confiamos, cómo trabajamos, cómo se ve un buen correo".',
						'Dos párrafos después, la carta introduce una excepción: "No todos los datos tienen que ser interoperables: los usuarios y las plataformas pueden esperar razonablemente que los historiales de conversación, las memorias, la personalización y otros estados internos permanezcan privados dentro de un agente o una plataforma anfitriona, y los proveedores pueden necesitar proteger información propietaria de sus modelos y sistemas."',
						'Lee esos dos fragmentos uno junto al otro. Estándares como MCP y AGENTS.md permiten que los agentes intercambien documentos e instrucciones entre aplicaciones, mientras la memoria acumulada sobre cómo trabajas realmente queda encerrada dentro de cada plataforma anfitriona.',
						'Steph Ango resumió el problema sin rodeos el 8 de diciembre en interoperable.md: "Cuando tus datos los almacena un tercero, conectar dos aplicaciones mediante una API propietaria no es interoperabilidad. Es acceso con permiso."',
						'Cuando tu trabajo vive en el servidor de un proveedor, moverlo depende de una sesión activa, una integración aprobada y términos de servicio que pueden cambiar en cualquier momento. La interoperabilidad real ya existe en tu disco en texto plano, Markdown, JSON, CSV y SQLite. Cualquier herramienta o agente local puede leer una carpeta sin conexión, sin cuenta y sin clave de API.',
					],
				},
				{
					id: 'notes-alone-are-not-enough',
					heading: 'Las notas locales resuelven solo una parte del problema',
					paragraphs: [
						'Esa respuesta acierta, pero se queda corta.',
						'La mayoría de las personas que guardan sus notas en Markdown local siguen organizando el resto de su vida o su empresa en servicios en la nube separados. Las tareas están en una app, el calendario en otra, y los tableros de proyectos, las transcripciones de reuniones, las notas de voz y los historiales de chat de IA viven cada uno en su propio servicio. Basta mirar la lista de firmantes de interoperable-context.org: discos en la nube, gestores de tareas, apps de dictado, grabadores de reuniones y wikis de equipo que prometen conectarse mediante API.',
						'Cuando solo tus notas están en el disco, un agente de IA que revisa tu carpeta ve apenas una fracción de tu trabajo. Para ver qué vence hoy, convertir una transcripción de reunión en tareas, revisar tu semana o recordar qué hablaste con un agente ayer, vuelves a unir tokens OAuth y conectores en la nube entre cinco servicios distintos. Tus notas son locales, mientras el resto de tu contexto sigue detrás de API con permiso.',
					],
					diagram: {
						src: '/blog/diagrams/interoperable-context-silos-es.webp',
						alt: 'Comparativa entre notas locales junto a cinco silos en la nube frente a una sola carpeta Markdown local con notas, tareas, proyectos, calendario, transcripciones y memoria de IA',
						caption: 'Guardar las notas en disco ayuda, pero los agentes solo ven el panorama completo cuando tareas, calendario, transcripciones y memoria de IA viven en la misma carpeta.',
						width: 1840,
						height: 860,
					},
				},
				{
					id: 'whole-workspace-in-one-folder',
					heading: 'Poner todo el espacio de trabajo en una sola carpeta',
					paragraphs: [
						'Por ese vacío estamos creando Noura. Noura es un espacio de trabajo de escritorio de código abierto bajo licencia MIT donde todo se guarda como archivos Markdown y archivos comunes dentro de una sola carpeta en tu computadora. Abre cualquier carpeta y empieza a escribir notas en el editor Markdown al instante.',
						'Más allá de los archivos, la búsqueda y el editor, todo en Noura funciona como plugins WebAssembly que puedes activar por carpeta. Hoy incluye ocho plugins integrados: Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción de reuniones, Chat y Orbs. Cualquiera puede crear plugins nuevos con el SDK, o pedirle a un Orb que ayude a construir uno, para lo que necesite un flujo personal o una empresa.',
						'Cada plugin guarda su estado duradero en Markdown común dentro de la misma carpeta. Si borras el índice local de búsqueda SQLite de Noura en cualquier momento, Noura reconstruye exactamente el mismo estado desde tus archivos. Como los modelos de IA leen y escriben Markdown con soltura, mantener todo tu trabajo en una carpeta Markdown local cambia lo que los agentes pueden hacer:',
					],
					bullets: [
						'El chat de IA y los Orbs de Noura pueden leer una transcripción de reunión, crear y asignar tareas, actualizar documentos de proyecto y guardar memoria directamente dentro de la carpeta.',
						'Agentes externos como Claude o Cursor pueden trabajar sobre el mismo espacio mediante noura mcp o leyendo la carpeta directamente en el disco, sin conexión y sin la API de un proveedor.',
						'Tu historial de chat de IA y tu memoria guardada también viven como archivos en tu carpeta, en lugar de quedar atrapados en una plataforma anfitriona.',
					],
					figure: {
						src: '/screens/files.webp',
						alt: 'Aplicación de escritorio de Noura mostrando una carpeta de archivos Markdown junto a una nota abierta',
						caption:
							'Cada nota, tarea, resumen de proyecto, evento de calendario, transcripción y chat de IA vive como un archivo común dentro de una sola carpeta que te pertenece.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'sync-and-open-source',
					heading: 'La sincronización y el código abierto también tienen que responder',
					paragraphs: [
						'Hay una razón legítima por la que la gente sigue volviendo a plataformas en la nube: quiere su espacio en más de un dispositivo y compartido con su equipo.',
						'El control local debe mantenerse cuando activas la sincronización. En Noura, la sincronización es opcional y se cifra de extremo a extremo antes de que un solo byte salga de tu equipo. Tanto la aplicación de escritorio como el servidor de sincronización son de código abierto bajo licencia MIT, así que puedes trabajar sin conexión para siempre sin crear una cuenta, alojar el servidor en tu propia infraestructura con SQLite o PostgreSQL, o usar nuestra sincronización cifrada alojada.',
						'También queremos ser claros sobre el estado actual de Noura: las versiones nativas de escritorio en Rust ya están disponibles para macOS, Windows y Linux en 0.6.0, mientras que las aplicaciones móviles siguen en la hoja de ruta.',
					],
				},
				{
					id: 'own-the-folder',
					heading: 'Sé dueño de toda la carpeta',
					paragraphs: [
						'Deberías poder copiar tu segundo cerebro personal o el espacio de tu empresa a un disco externo, versionarlo con Git, abrir cualquier archivo en otro editor dentro de diez años o apuntar un modelo de IA nuevo a toda la carpeta mañana sin pedirle permiso a ninguna plataforma.',
						'Descarga Noura gratis para macOS, Windows o Linux en noura.app, abre una carpeta en tu computadora y mantén tus notas, tareas, calendario, transcripciones y contexto de IA en un solo lugar bajo tu control.',
					],
				},
			],
			takeaways: [
				'La carta Interoperable Context del 7 de diciembre deja los historiales de conversación, las memorias y la personalización dentro de cada plataforma anfitriona.',
				'Guardar notas en Markdown local ayuda, pero las tareas, calendarios, transcripciones y chats de IA siguen en silos en la nube si viven en apps separadas.',
				'Noura reúne notas, tareas, proyectos, calendario, transcripciones de reuniones e IA en una sola carpeta Markdown local bajo licencia MIT, con sincronización cifrada de extremo a extremo opcional.',
			],
			relatedLinks: [
				{ label: 'Explorar IA y Orbs', href: '/es/product/ai/' },
				{ label: 'Explorar Tareas', href: '/es/product/tasks/' },
				{ label: 'Ver planes de sincronización', href: '/es/pricing/' },
			],
			faqs: [
				{
					question:
						'¿Cuál es la diferencia entre interoperable-context.org e interoperable.md?',
					answer:
						'La carta del 7 de diciembre de 2026 en interoperable-context.org propone protocolos compartidos como MCP y AGENTS.md, pero deja los historiales de conversación, memorias y personalización como datos privados de cada plataforma anfitriona. La respuesta del 8 de diciembre en interoperable.md sostiene que las API sobre datos alojados por terceros son acceso con permiso, y que la interoperabilidad real se apoya en archivos locales abiertos que te pertenecen.',
				},
				{
					question: '¿Pueden trabajar agentes de IA externos directamente en un espacio de Noura?',
					answer:
						'Sí. Las herramientas externas pueden conectarse mediante noura mcp usando los mismos servicios en Rust que Noura, o leer y editar los archivos Markdown directamente en tu carpeta sin conexión, sin claves de API en la nube ni inicios de sesión.',
				},
				{
					question: '¿Dónde guarda Noura las tareas, los eventos de calendario y los chats de IA?',
					answer:
						'Cada plugin guarda su estado duradero como archivos Markdown y archivos comunes dentro de tu carpeta de trabajo. El índice local de búsqueda SQLite es desechable y se reconstruye desde el disco si se borra.',
				},
				{
					question: '¿Noura requiere sincronización en la nube o una cuenta?',
					answer:
						'No. La aplicación de escritorio bajo licencia MIT funciona sin conexión para siempre y sin cuenta. La sincronización cifrada de extremo a extremo es opcional y ofrece planes alojados desde un plan Gratis de 100 MB, o puedes alojar tú mismo el servidor MIT en SQLite o PostgreSQL.',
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
				src: '/blog/noura-vs-obsidian.webp',
				alt: 'Noura vs. Obsidian comparison graphic showing the Noura and Obsidian app marks side by side',
				caption:
					'Noura Tasks runs as a built-in WebAssembly plugin with its own native desktop interface, filters, and due dates backed by plain files in your folder.',
				width: 1200,
				height: 630,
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
					diagram: {
						src: '/blog/diagrams/noura-vs-obsidian-tasks-en.webp',
						alt: 'Comparison of Obsidian emoji task syntax and query blocks versus Noura native Tasks view with due date, priority, and recurrence controls',
						caption: 'Noura turns the same task workflow into native controls backed by clean Markdown and YAML frontmatter.',
						width: 1840,
						height: 860,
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
				src: '/blog/noura-vs-obsidian.webp',
				alt: 'Visuel comparatif Noura et Obsidian affichant les deux logos côte à côte',
				caption:
					'Noura Tâches fonctionne comme une extension WebAssembly intégrée, avec une véritable interface de bureau, des filtres et des échéances enregistrées dans vos fichiers.',
				width: 1200,
				height: 630,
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
					diagram: {
						src: '/blog/diagrams/noura-vs-obsidian-tasks-fr.webp',
						alt: 'Comparatif entre la syntaxe de tâches à émojis d’Obsidian et la vue Tâches native de Noura avec échéances, priorités et récurrence',
						caption: 'Noura remplace la syntaxe à émojis par des vues natives adossées à des fichiers Markdown propres avec en-tête YAML.',
						width: 1840,
						height: 860,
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
		es: {
			slug: 'noura-vs-obsidian',
			title:
				'Noura vs. Obsidian: tareas y calendario nativos sobre archivos Markdown simples',
			metaTitle: 'Noura vs. Obsidian: tareas y calendario nativos en Markdown',
			description:
				'Compara Noura y Obsidian en tareas y calendario nativos, velocidad en Rust, archivos Markdown simples, licencia MIT y sincronización cifrada gratis o autoalojada.',
			category: 'Comparativa',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: '7 de diciembre de 2026',
			readingTime: '8 min de lectura',
			author: 'Equipo de Noura',
			lead: 'Obsidian demostró que los archivos Markdown locales superan a las bases de datos en la nube, pero gestionar tareas y horarios ahí adentro sigue sintiéndose añadido a la fuerza. Noura conserva tu carpeta de Markdown simple y te da Tareas, Calendario, Proyectos en Rust nativo y sincronización MIT desde el primer día.',
			heroVisual: {
				src: '/blog/noura-vs-obsidian.webp',
				alt: 'Gráfico comparativo de Noura y Obsidian con los logotipos de ambas aplicaciones lado a lado',
				caption:
					'Noura Tareas funciona como un plugin WebAssembly integrado con interfaz de escritorio nativa, filtros y fechas de vencimiento respaldados por archivos simples en tu carpeta.',
				width: 1200,
				height: 630,
			},
			sections: [
				{
					id: 'stronger-defaults',
					heading:
						'Obsidian te obliga a armar tareas y calendarios con plugins y sintaxis',
					paragraphs: [
						'Obsidian es un editor de notas Markdown y wiki personal excelente. La fricción aparece en cuanto intentas llevar tus tareas diarias, tu calendario semanal y tus proyectos activos dentro de la misma bóveda.',
						'Como Obsidian trata los documentos de notas como su lienzo principal, sumar gestión de tareas o agenda implica buscar y configurar plugins comunitarios como Tasks, Dataview, Full Calendar, Kanban y Periodic Notes. Cada plugin tiene su propio mantenedor, ritmo de actualizaciones, panel de ajustes y particularidades de CSS.',
						'Peor aún, guardar el estado de las tareas dentro del texto de la nota obliga a usar convenciones incómodas en línea. Terminas memorizando emojis para fechas de vencimiento, prioridades y recurrencia, y pegando bloques de consulta de Dataview o Tasks dentro de archivos Markdown solo para ver qué vence hoy.',
					],
					diagram: {
						src: '/blog/diagrams/noura-vs-obsidian-tasks-es.webp',
						alt: 'Comparativa entre la sintaxis de tareas con emojis y bloques de consulta de Obsidian frente a la vista nativa de Tareas de Noura con controles de fecha, prioridad y recurrencia',
						caption: 'Noura convierte ese mismo flujo de tareas en controles nativos respaldados por archivos Markdown limpios con encabezado YAML.',
						width: 1840,
						height: 860,
					},
				},
				{
					id: 'native-plugins',
					heading:
						'Por qué la arquitectura de núcleo y plugins de Noura cambia lo que puede hacer un plugin',
					paragraphs: [
						'En Noura, los plugins no son un parche pegado al costado de un editor de notas. El núcleo en Rust es pequeño a propósito: se encarga de los archivos locales, el editor Markdown WYSIWYG, la búsqueda instantánea de texto completo y el motor local de voz. Todo lo demás, incluidos Tareas, Proyectos, Calendario, chat de IA, Dictado y Transcripción de reuniones, es un plugin WebAssembly.',
						'Tanto los plugins oficiales como los de terceros se ejecutan dentro de Wasmtime sobre el mismo límite de permisos y se dibujan con el conjunto de controles nativos de escritorio de Noura. Ese diseño permite pantallas mucho más completas que modificar líneas de Markdown dentro de una nota.',
						'Por eso, las vistas integradas de Tareas, Calendario y Proyectos de Noura se ven y funcionan como aplicaciones de productividad dedicadas desde que las abres. Tienes cuadrículas interactivas de mes, semana y día, tableros de proyectos, vistas filtradas de tareas y enlaces en un clic hacia tus notas sin perder modularidad. Si una carpeta solo necesita notas Markdown, desactivas esos plugins para esa carpeta.',
					],
					figure: {
						src: '/screens/calendar.webp',
						alt: 'Aplicación de escritorio de Noura mostrando la vista nativa del plugin Calendario enlazada a los archivos del espacio',
						caption:
							'Noura Calendario ofrece una vista de agenda completa como plugin WebAssembly oficial mientras lee y escribe archivos comunes del espacio de trabajo.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'markdown-files',
					heading:
						'Conservas todas las ventajas de los archivos Markdown simples',
					paragraphs: [
						'Elegir mejores herramientas integradas nunca significa volver a una base de datos propietaria en la nube. Noura guarda tus notas, tareas, resúmenes de proyecto, registros de calendario y transcripciones como archivos Markdown y archivos comunes dentro de una carpeta que tú controlas.',
						'Puedes editar cualquier nota en VS Code, Vim u Obsidian, seguir los cambios en Git o respaldar la carpeta con rsync. Noura mantiene un índice local SQLite únicamente como caché desechable: borra cada archivo index.sqlite del disco y Noura reconstruye exactamente el mismo estado desde tus archivos Markdown.',
						'Las notas sin cambios permanecen idénticas byte a byte al abrir, mostrar y cerrar, y los identificadores estables sobreviven a movimientos y cambios de nombre entre carpetas.',
					],
				},
				{
					id: 'rust-performance',
					heading:
						'Arranque más rápido y menor consumo de memoria en Rust nativo',
					paragraphs: [
						'Obsidian corre sobre Electron, que empaqueta un proceso completo de navegador Chromium y un entorno JavaScript por ventana. Cargar varios plugins comunitarios para tareas, calendarios y consultas añade más peso en memoria y frena el arranque en frío.',
						'Noura está escrito en Rust con una interfaz nativa en modo inmediato construida con egui y eframe. Abrir carpetas grandes, buscar entre notas Markdown y transcripciones y alternar entre Tareas, Calendario y notas se mantiene ágil usando bastante menos RAM que un espacio basado en Electron.',
					],
				},
				{
					id: 'open-source-and-sync',
					heading:
						'Código abierto MIT, más sincronización cifrada gratis y autoalojable',
					paragraphs: [
						'Una de las críticas más frecuentes a Obsidian es que su aplicación de escritorio y su servidor de sincronización son software propietario de código cerrado. Si te importa revisar el código que toca tus notas privadas, tienes que confiar a ciegas.',
						'Noura es completamente de código abierto bajo licencia MIT, tanto el cliente nativo de escritorio en Rust como el servidor oficial de sincronización. Las funciones locales funcionan sin conexión para siempre, sin cuenta ni telemetría obligatoria.',
						'Al igual que en Obsidian, nunca pagas por usar la aplicación de Noura en tu computadora. Solo pagas si quieres que alojemos la sincronización cifrada de extremo a extremo, y Noura incluye un plan Gratis (100 MB, 1 espacio de trabajo, hasta 4 miembros) donde Obsidian Sync cobra desde el primer día. Standard ($4/mes anual) y Plus ($8/mes anual) igualan los precios de Obsidian Sync y suman uso compartido en equipo para hasta 20 miembros por espacio.',
						'Si prefieres no pagar nunca por sincronización alojada, puedes ejecutar tú mismo el servidor oficial MIT sobre SQLite o PostgreSQL sin costo de licencia.',
					],
				},
				{
					id: 'comparison-table',
					heading: 'Comparativa lado a lado: Noura vs. Obsidian',
					paragraphs: [
						'Ambas aplicaciones comparten el compromiso con los archivos Markdown locales. Se diferencian en lo que traen por defecto, en el alcance de sus plugins, en la licencia del código y en la sincronización autoalojada.',
					],
					table: {
						headers: ['Capacidad', 'Noura', 'Obsidian'],
						rows: [
							[
								'Licencia de la app de escritorio',
								'Gratis, código abierto MIT (Rust + egui)',
								'Gratis para uso personal y comercial; código cerrado',
							],
							[
								'Rendimiento y memoria',
								'Binario nativo en Rust; arranque rápido y menor consumo de RAM',
								'Entorno Electron / Chromium; mayor consumo de RAM al sumar plugins',
							],
							[
								'Formato de almacenamiento',
								'Markdown simple y archivos comunes en disco; caché SQLite desechable',
								'Archivos Markdown simples en una carpeta local',
							],
							[
								'Tareas y Calendario por defecto',
								'Plugins Wasm nativos integrados de Tareas, Calendario y Proyectos',
								'Requiere plugins comunitarios de terceros y sintaxis en Markdown',
							],
							[
								'Sistema de plugins',
								'WebAssembly aislado (SDK en Rust o TypeScript) con controles nativos',
								'API de JavaScript / Electron acotadas a la app Electron',
							],
							[
								'Voz y transcripción',
								'Plugins locales integrados de Dictado y Transcripción de reuniones',
								'Solo mediante plugins comunitarios',
							],
							[
								'Integración de IA y MCP',
								'Chat de IA, Orbs y servidor MCP integrados (claves propias u Ollama local)',
								'Solo mediante plugins comunitarios',
							],
							[
								'Sincronización E2EE alojada',
								'Gratis (100 MB), Standard $4/mes anual (1 GB), Plus $8/mes anual (10 GB)',
								'Sin plan gratis; Standard $4/mes anual (1 GB), Plus $8/mes anual (10 GB)',
							],
							[
								'Espacios compartidos en equipo',
								'Incluido en planes de sincronización (hasta 4 en Gratis / 20 en Standard y Plus)',
								'Bóvedas compartidas en planes pagos (Publish/Catalyst aparte)',
							],
							[
								'Sincronización autoalojada oficial',
								'Servidor oficial MIT (SQLite o PostgreSQL)',
								'Sin servidor oficial; plugins comunitarios o sincronización de terceros',
							],
							[
								'Plataformas',
								'macOS, Windows, Linux (móvil en plan)',
								'macOS, Windows, Linux, iOS, Android',
							],
						],
					},
				},
				{
					id: 'where-obsidian-wins',
					heading: 'Qué concesiones conviene evaluar antes de cambiar',
					paragraphs: [
						'Obsidian lleva más años y ya ofrece aplicaciones móviles para iOS y Android junto con un catálogo de más de 2,000 plugins comunitarios y publicación web. Noura está en desarrollo activo 0.4.x para macOS, Windows y Linux mientras avanzan los clientes móviles.',
						'Si editar desde tu teléfono hoy mismo o un plugin muy específico de grafos es imprescindible, Obsidian cubre esa necesidad. En todo lo demás, Noura te da una aplicación de escritorio en Rust más rápida, Tareas, Calendario, Proyectos, dictado por voz y transcripción de reuniones desde el primer día, y código abierto MIT tanto para la app como para el servidor de sincronización.',
					],
					figure: {
						src: '/blog/apps/obsidian.webp',
						alt: 'Interfaz de escritorio de Obsidian en modo oscuro con árbol de archivos, nota Markdown, vista de grafo y menciones enlazadas',
						caption:
							'Obsidian en modo oscuro con la barra lateral de archivos y etiquetas, una nota Markdown abierta junto a la vista de grafo y los paneles de esquema y enlaces entrantes a la derecha.',
						width: 1920,
						height: 1018,
					},
				},
				{
					id: 'which-one',
					heading: 'Empieza en dos minutos sobre tu propia carpeta',
					paragraphs: [
						'No hace falta reconstruir tu bóveda ni depender de un proveedor cerrado para mejorar tu espacio de trabajo. Descarga Noura gratis para macOS, Windows o Linux, copia una carpeta Markdown para probar sin riesgo, activa Tareas y Calendario en Ajustes > Complementos y conserva cada archivo compatible byte a byte.',
					],
				},
			],
			takeaways: [
				'Tareas nativas, tableros Kanban de Proyectos y Calendario vienen integrados sin sintaxis de emojis.',
				'La velocidad nativa en Rust usa menos memoria que Electron manteniendo archivos Markdown comunes.',
				'Aplicación de escritorio y servidor de sincronización bajo licencia MIT con plan Gratis de 100 MB o autoalojamiento a $0.',
			],
			relatedLinks: [
				{ label: 'Explorar Tareas', href: '/es/product/tasks/' },
				{ label: 'Explorar Calendario', href: '/es/product/calendar/' },
				{ label: 'Guía para Linux', href: '/es/solutions/linux/' },
			],
			faqs: [
				{
					question: '¿Puedo abrir mi carpeta actual de bóveda de Obsidian en Noura?',
					answer:
						'Sí. Apunta Noura a cualquier carpeta con archivos Markdown en tu disco. Noura lee las notas Markdown directamente y deja los archivos sin cambios idénticos byte a byte al abrir y cerrar. Haz un respaldo o prueba primero sobre una copia si quieres cero riesgo mientras comparas ambos programas.',
				},
				{
					question: '¿Tengo que pagar algo para usar Noura?',
					answer:
						'No. La aplicación de escritorio es gratis y de código abierto MIT en macOS, Windows y Linux, sin cuenta obligatoria. Incluso la sincronización cifrada de extremo a extremo alojada incluye un plan Gratis (100 MB, 1 espacio, hasta 4 miembros), y puedes autoalojar el servidor MIT sin costo de licencia.',
				},
				{
					question:
						'¿En qué se diferencia el sistema de plugins de Noura de los plugins comunitarios de Obsidian?',
					answer:
						'En Noura, los flujos principales como Tareas, Proyectos, Calendario, IA y Voz vienen como plugins WebAssembly oficiales ejecutados dentro de Wasmtime sobre el mismo SDK y límite de permisos que los plugins de terceros. Los plugins muestran vistas de escritorio nativas y piden permisos explícitos aprobados por el usuario.',
				},
				{
					question: '¿Noura tiene aplicaciones móviles?',
					answer:
						'Todavía no. Hoy Noura corre de forma nativa en macOS, Windows y Linux. Como app-core concentra la lógica del producto sin depender de la interfaz gráfica, los clientes móviles forman parte de la hoja de ruta.',
				},
				{
					question:
						'¿Qué pasa si solo quiero notas Markdown sin tareas ni IA?',
					answer:
						'Cada plugin de flujo en Noura es opcional y se activa o desactiva por carpeta. Apaga Tareas, Proyectos, Calendario, Voz e IA, y Noura funciona simplemente como un editor Markdown local rápido.',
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
				src: '/blog/noura-vs-notion.webp',
				alt: 'Noura vs. Notion comparison graphic showing the Noura and Notion app marks side by side',
				caption:
					'Noura keeps notes, tasks, and AI context in ordinary Markdown files inside a folder on your disk instead of a cloud database.',
				width: 1200,
				height: 630,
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
					diagram: {
						src: '/blog/diagrams/noura-vs-notion-export-en.webp',
						alt: 'Comparison of four manual Notion export steps versus copying or tracking a local Noura Markdown folder in Git',
						caption: 'Leaving a hosted database takes a multi-step export and manual cleanup. A Noura workspace is already a folder you can copy or commit.',
						width: 1840,
						height: 820,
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
				src: '/blog/noura-vs-notion.webp',
				alt: 'Visuel comparatif Noura et Notion affichant les deux logos côte à côte',
				caption:
					'Noura garde vos notes, vos tâches et le contexte IA dans de vrais fichiers Markdown locaux plutôt que dans une base cloud.',
				width: 1200,
				height: 630,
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
					diagram: {
						src: '/blog/diagrams/noura-vs-notion-export-fr.webp',
						alt: 'Comparatif entre les quatre étapes manuelles d’export Notion et la copie directe d’un dossier Markdown Noura',
						caption: 'Quitter une base hébergée demande un export suivi d’un nettoyage manuel. Un espace Noura est déjà un dossier prêt à copier ou suivre dans Git.',
						width: 1840,
						height: 820,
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
		es: {
			slug: 'noura-vs-notion',
			title:
				'Noura vs. Notion: un espacio para humanos e IA sin una base de datos propietaria',
			metaTitle: 'Noura vs. Notion: espacio Markdown abierto sin encierro',
			description:
				'Compara Noura y Notion: inicio rápido con carpetas, portabilidad en Markdown simple frente a bases cerradas, transcripción local, código MIT y costos de sincronización.',
			category: 'Comparativa',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: '7 de diciembre de 2026',
			readingTime: '8 min de lectura',
			author: 'Equipo de Noura',
			lead: 'Notion mete notas, tareas y calendario en bloques anidados y una base de datos cerrada en la nube con la que rara vez se empieza sin fricción. Noura reúne notas, Tareas, Calendario, Transcripción local de reuniones e IA dentro de una sola carpeta Markdown simple en tu laptop.',
			heroVisual: {
				src: '/blog/noura-vs-notion.webp',
				alt: 'Gráfico comparativo de Noura y Notion con los logotipos de ambas aplicaciones lado a lado',
				caption:
					'Noura guarda notas, tareas y contexto de IA en archivos Markdown comunes dentro de una carpeta en tu disco en lugar de una base de datos en la nube.',
				width: 1200,
				height: 630,
			},
			sections: [
				{
					id: 'getting-started',
					heading:
						'Por qué cuesta arrancar en Notion y por qué las carpetas encajan al instante',
					paragraphs: [
						'Mucha gente prueba Notion porque tener notas, tareas, tableros de proyectos y calendario juntos es realmente útil. El problema es que Notion te obliga a aprender su propio modelo de objetos antes de que el trabajo cotidiano fluya.',
						'En Notion, todo es un bloque dentro de una página, las páginas viven dentro de otras páginas y los flujos organizados piden crear bases de datos, relaciones, vistas enlazadas y plantillas. Para muchas personas esa jerarquía nunca termina de cuadrar: pasas la mañana reordenando páginas dentro de páginas en lugar de terminar el trabajo que contienen.',
						'Noura invierte ese punto de partida. Ya sabes cómo funcionan las carpetas y los archivos Markdown. Abre cualquier carpeta en tu computadora, empieza a escribir en el editor Markdown WYSIWYG y activa Tareas, Proyectos o Calendario en esa carpeta solo cuando necesites estructura.',
					],
				},
				{
					id: 'no-proprietary-database',
					heading:
						'Un cerebro compartido para tu empresa y la IA guardado en archivos comunes',
					paragraphs: [
						'Notion se presenta como el espacio de trabajo y cerebro compartido para equipos e IA. Muchas empresas usan Notion como base central porque documentos, tareas y conocimiento viven juntos. El inconveniente es que todo tu espacio reside en una base de datos cerrada y propietaria en la nube.',
						'Si alguna vez quieres salir de Notion, hacer un respaldo limpio o conectar tus flujos con scripts locales y agentes de programación, la exportación entrega archivos ZIP de Markdown plano y tablas CSV que rompen relaciones y dejan restos de formato.',
						'Noura también funciona como cerebro compartido para humanos e IA, pero sin encerrar tu conocimiento en la base de un proveedor. Cada nota, tarea, resumen de proyecto, registro de calendario y transcripción de reunión vive como archivo Markdown o archivo estándar dentro de una carpeta real en tu laptop. Puedes copiar esa carpeta, pegarla en un disco externo, subirla a Git o abrir cualquier nota en otro editor al instante.',
					],
					diagram: {
						src: '/blog/diagrams/noura-vs-notion-export-es.webp',
						alt: 'Comparativa entre los cuatro pasos manuales de exportación en Notion frente a copiar o versionar en Git una carpeta Markdown local de Noura',
						caption: 'Salir de una base alojada exige exportar en varios pasos y limpiar archivos a mano. Un espacio de Noura ya es una carpeta lista para copiar o versionar en Git.',
						width: 1840,
						height: 820,
					},
				},
				{
					id: 'customizable-plugins',
					heading:
						'Personalización de código abierto en lugar de conformarte con lo que ofrece el proveedor',
					paragraphs: [
						'Notion es software propietario con un conjunto fijo de funciones. Más allá de conectar scripts externos por API o incrustar páginas web, no puedes cambiar cómo funciona Notion, revisar su código ni sustituir sus vistas integradas. Te quedas con los flujos que Notion decida lanzar.',
						'Noura es código abierto bajo licencia MIT y se arma con plugins WebAssembly modulares sobre un núcleo pequeño en Rust. Cada herramienta integrada, incluidas Tareas, Proyectos, Calendario, chat de IA, Dictado y Transcripción de reuniones, usa exactamente el mismo SDK público de Rust y TypeScript disponible para cualquiera.',
						'Activa solo los plugins que necesita una carpeta, reemplaza uno oficial por una alternativa comunitaria o crea tu propio plugin con paneles nativos de escritorio respaldados por los archivos de tu espacio.',
					],
				},
				{
					id: 'native-rust-and-ai',
					heading:
						'Velocidad nativa en Rust, transcripción local de reuniones e IA sin encierro',
					paragraphs: [
						'Como Notion es una aplicación web en la nube empaquetada para escritorio, abrir espacios depende de la conexión a internet y del peso de un motor de navegador. Noura está construido de forma nativa en Rust con egui: arranca al instante, la búsqueda local en notas Markdown y transcripciones funciona sin conexión y el consumo de memoria se mantiene bajo.',
						'Una de las funciones estrella de Notion es AI Meeting Notes, que transcribe y resume reuniones en la nube. El acceso completo exige Notion Business ($20 por miembro al mes en pago anual). Noura incluye su propio plugin integrado de Transcripción de reuniones completamente gratis en la app de escritorio MIT: captura micrófono y audio del sistema directamente en tu computadora y guarda transcripciones Markdown buscables dentro de tu carpeta sin subir audio a servidores externos.',
						'Combina esas transcripciones locales con dictado por voz, chat de IA, automatizaciones con Orbs y el servidor MCP integrado. Conecta tus propias claves de API guardadas en el llavero de tu sistema operativo (OpenAI, Anthropic, Google Gemini, OpenRouter o cualquier endpoint compatible), trabaja completamente sin conexión con modelos locales de Ollama o conecta Claude Desktop y Cursor mediante noura-mcp sobre tus archivos reales.',
					],
					figure: {
						src: '/screens/files.webp',
						alt: 'Aplicación de escritorio de Noura mostrando un árbol limpio de carpetas junto a una nota Markdown abierta',
						caption:
							'Todo tu espacio de Noura vive como archivos Markdown y archivos comunes en una carpeta de tu laptop que puedes copiar y pegar donde quieras.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'open-source-and-pricing',
					heading:
						'Código abierto MIT y sincronización por cuenta en lugar de cobro por asiento',
					paragraphs: [
						'Notion es software cerrado en la nube. En Notion Plus ($10 por miembro al mes en pago anual) solo obtienes una prueba limitada de Notion AI; Notion AI completo y AI Meeting Notes requieren Business a $20 por miembro al mes en pago anual, es decir, $2,400 al año para un equipo de 10 personas.',
						'La aplicación de escritorio de Noura y el servidor oficial de sincronización son ambos de código abierto bajo licencia MIT. La aplicación de escritorio es gratis en macOS, Windows y Linux, sin cuenta obligatoria.',
						'Si quieres sincronizar entre dispositivos o trabajar en equipo, Noura ofrece sincronización alojada cifrada de extremo a extremo cobrada por cuenta y no por asiento: Gratis ($0/mes, 100 MB, 1 espacio, hasta 4 miembros), Standard ($4/mes anual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual, 10 GB o 100 GB a $16/mes anual, 10 espacios, hasta 20 miembros). También puedes autoalojar el servidor oficial MIT sobre SQLite o PostgreSQL sin costo de software.',
					],
				},
				{
					id: 'comparison-table',
					heading: 'Comparativa lado a lado: Noura vs. Notion',
					paragraphs: [
						'Notion y Noura combinan notas, tareas, proyectos, calendario e IA, pero siguen caminos opuestos en propiedad de archivos, licencia de código y precios.',
					],
					table: {
						headers: ['Capacidad', 'Noura', 'Notion'],
						rows: [
							[
								'Almacenamiento y portabilidad',
								'Archivos Markdown y comunes en una carpeta normal; copiar y pegar donde quieras',
								'Base de datos propietaria en la nube; exportación manual a Markdown/CSV',
							],
							[
								'Modelo mental',
								'Carpetas, archivos y herramientas Wasm opcionales por carpeta (Tareas, Proyectos, Calendario)',
								'Bloques anidados, páginas dentro de páginas, bases relacionales y vistas enlazadas',
							],
							[
								'Licencia y transparencia',
								'Código abierto MIT (app de escritorio Rust + servidor oficial de sincronización)',
								'Plataforma propietaria de código cerrado en la nube',
							],
							[
								'Personalización y plugins',
								'Plugins WebAssembly reemplazables (SDK Rust o TypeScript) con interfaz nativa',
								'Funciones cerradas; limitado a vistas integradas e incrustaciones por API externa',
							],
							[
								'Rendimiento y uso sin conexión',
								'Binario nativo Rust + egui; uso completo sin conexión y poca RAM',
								'Envoltorio web/Electron centrado en la nube; modo sin conexión limitado',
							],
							[
								'Tareas, Proyectos y Calendario',
								'Plugins Wasm nativos integrados que leen y escriben archivos del espacio',
								'Bases de datos, vistas Kanban y app separada Notion Calendar',
							],
							[
								'IA y transcripción de reuniones',
								'Transcripción local gratis (micrófono + audio del sistema), Dictado, IA con claves propias u Ollama, Orbs y MCP',
								'AI Meeting Notes y Notion AI completo requieren Business ($20/miembro/mes anual)',
							],
							[
								'Privacidad de sincronización',
								'Sincronización cifrada de extremo a extremo de conocimiento cero (cifra antes de subir)',
								'Cifrado en tránsito y en reposo gestionado por el proveedor (no E2EE)',
							],
							[
								'Precio para equipos',
								'Por cuenta: Gratis ($0, hasta 4), Standard ($4/mes anual, hasta 20), Plus ($8/mes anual)',
								'Por asiento: Plus $10/miembro/mes anual, Business $20/miembro/mes anual',
							],
							[
								'Autoalojamiento',
								'Servidor oficial MIT sobre SQLite o PostgreSQL',
								'Ninguno (solo nube alojada)',
							],
							[
								'Plataformas',
								'macOS, Windows, Linux (móvil en plan)',
								'Web, macOS, Windows, iOS, Android',
							],
						],
					},
				},
				{
					id: 'where-notion-wins',
					heading: 'Las concesiones prácticas que vale la pena considerar',
					paragraphs: [
						'Notion funciona en cualquier navegador y ya cuenta con apps para iOS y Android, SSO SAML y fórmulas tipo hoja de cálculo para organizaciones grandes. Noura está en desarrollo activo 0.4.x para macOS, Windows y Linux con los clientes móviles en la hoja de ruta.',
						'A menos que el acceso desde el navegador y los cálculos entre múltiples tablas pesen más que ser dueño de tus datos, Noura te da un espacio más sereno, rápido y de código abierto MIT sobre tus propios archivos, sin cargos por asiento.',
					],
					figure: {
						src: '/blog/apps/notion.webp',
						alt: 'Página de Notion con una nota de reunión diaria, listas desplegables de acciones y un gráfico de barras de tareas por estado',
						caption:
							'Una página de reunión diaria en Notion que combina listas desplegables de acciones con un gráfico de barras incrustado para seguir tareas por estado.',
						width: 1920,
						height: 1300,
					},
				},
				{
					id: 'which-one',
					heading: 'Empieza en dos minutos con una sola carpeta',
					paragraphs: [
						'Ahorra tiempo evitando reconstruir tu día entre bloques anidados y bases propietarias en la nube. Descarga Noura gratis en macOS, Windows o Linux, abre una carpeta normal en tu laptop, activa Tareas, Proyectos, Calendario, Transcripción o IA por carpeta y conserva el control total sobre cada archivo.',
					],
				},
			],
			takeaways: [
				'Carpetas comunes en tu laptop reemplazan los bloques anidados y la base propietaria de Notion.',
				'Código abierto MIT con plugins WebAssembly personalizables y transcripción local de reuniones gratis.',
				'Sincronización cifrada por cuenta para hasta 20 miembros en lugar de $10 a $20 por asiento.',
			],
			relatedLinks: [
				{ label: 'Explorar Transcripción de reuniones', href: '/es/product/transcription/' },
				{ label: 'IA local y MCP', href: '/es/product/ai/' },
				{ label: 'Comparar planes de sincronización', href: '/es/pricing/' },
			],
			faqs: [
				{
					question:
						'¿Puedo sacar limpiamente de Notion la base de conocimiento de mi empresa o la mía personal más adelante?',
					answer:
						'En Notion, exportar espacios complejos produce archivos Markdown aplanados y tablas CSV llenas de sufijos UUID. En Noura no hace falta exportar nada: tu espacio ya es una carpeta estándar de archivos Markdown en disco que puedes copiar, pegar, respaldar o abrir en otra aplicación cuando quieras.',
				},
				{
					question:
						'¿Por qué es más fácil empezar en Noura que en Notion?',
					answer:
						'No tienes que aprender bloques anidados ni armar plantillas de bases de datos solo para organizar notas, tareas y fechas. Abre una carpeta en tu computadora y activa Tareas, Proyectos, Calendario, Voz o IA por carpeta.',
				},
				{
					question: '¿Cómo se compara el precio de Noura con el de Notion para un equipo?',
					answer:
						'Notion cobra por asiento ($10/miembro/mes anual en Plus y $20/miembro/mes anual en Business con Notion AI completo). Noura no cobra por asiento: la sincronización E2EE alojada empieza gratis para hasta 4 miembros y cubre hasta 20 miembros en Standard ($4/mes anual) o Plus ($8/mes anual), o $0 en software si la autoalojas.',
				},
				{
					question:
						'¿Noura cobra un extra por el chat de IA o la transcripción de reuniones?',
					answer:
						'No. El dictado por voz local y la transcripción local de reuniones corren gratis en tu equipo. El chat de IA y los Orbs usan tus propias claves de API o modelos locales de Ollama sin recargos de Noura.',
				},
				{
					question: '¿Noura funciona sin conexión y sin navegador?',
					answer:
						'Sí. Noura es una aplicación nativa de escritorio en Rust, no un envoltorio web en la nube. Lectura, escritura, búsqueda de texto completo, Tareas, Proyectos, Calendario, dictado, transcripción e IA con Ollama funcionan sin conexión y sin cuenta.',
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
				src: '/blog/noura-vs-clickup.webp',
				alt: 'Noura vs. ClickUp comparison graphic showing the Noura and ClickUp app marks side by side',
				caption:
					'Noura ships native Calendar, Tasks, Projects, Notes, Voice, and AI as modular WebAssembly plugins over plain Markdown files.',
				width: 1200,
				height: 630,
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
					diagram: {
						src: '/blog/diagrams/noura-vs-clickup-workflows-en.webp',
						alt: 'Comparison of customizing ClickUp through global ClickApps and paid tiers versus enabling modular Noura WebAssembly plugins per folder',
						caption: 'ClickUp locks customization behind workspace toggles and tier upgrades. Noura lets you turn plugins on per folder or build your own.',
						width: 1840,
						height: 820,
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
				src: '/blog/noura-vs-clickup.webp',
				alt: 'Visuel comparatif Noura et ClickUp affichant les deux logos côte à côte',
				caption:
					'Noura réunit Calendrier, Tâches, Projets, Notes, Voix et IA sous forme d’extensions WebAssembly modulaires sur de simples fichiers Markdown.',
				width: 1200,
				height: 630,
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
					diagram: {
						src: '/blog/diagrams/noura-vs-clickup-workflows-fr.webp',
						alt: 'Comparatif entre la personnalisation de ClickUp via ClickApps payants et les extensions WebAssembly modulaires de Noura activées par dossier',
						caption: 'ClickUp limite la personnalisation aux options globales et aux forfaits supérieurs. Noura active chaque extension dossier par dossier.',
						width: 1840,
						height: 820,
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
		es: {
			slug: 'noura-vs-clickup',
			title:
				'Noura vs. ClickUp: la alternativa de código abierto escrita en Rust',
			metaTitle: 'Noura vs. ClickUp: alternativa de código abierto en Rust',
			description:
				'Compara Noura como alternativa de código abierto a ClickUp escrita en Rust con Tareas, Calendario, plugins WebAssembly, transcripción local y sincronización MIT.',
			category: 'Comparativa',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: '7 de diciembre de 2026',
			readingTime: '8 min de lectura',
			author: 'Equipo de Noura',
			lead: 'ClickUp intenta reemplazar todas las herramientas de un equipo en una sola interfaz cerrada en la nube con facturas por usuario que no paran de subir. Noura es la alternativa de código abierto bajo licencia MIT escrita en Rust, con velocidad nativa, carpetas Markdown simples y plugins WebAssembly extensibles.',
			heroVisual: {
				src: '/blog/noura-vs-clickup.webp',
				alt: 'Gráfico comparativo de Noura y ClickUp con los logotipos de ambas aplicaciones lado a lado',
				caption:
					'Noura incluye Calendario, Tareas, Proyectos, Notas, Voz e IA como plugins WebAssembly modulares sobre archivos Markdown simples.',
				width: 1200,
				height: 630,
			},
			sections: [
				{
					id: 'open-source-alternative',
					heading:
						'La alternativa de código abierto a ClickUp, sin el ruido de la nube',
					paragraphs: [
						'Los equipos prueban ClickUp cuando se cansan de saltar entre herramientas separadas para documentos, listas de tareas, tableros Kanban, horarios y minutas. ClickUp junta esos flujos, pero los encierra todos dentro de una plataforma propietaria en la nube controlada por un solo proveedor.',
						'Noura persigue el mismo objetivo cambiando los cimientos. Tanto la aplicación de escritorio como su servidor oficial de sincronización son de código abierto bajo licencia MIT. Tus documentos, listas de tareas, tableros de proyecto, eventos de calendario y transcripciones viven como archivos Markdown comunes en una carpeta que es tuya.',
						'Ningún proveedor retiene el conocimiento de tu empresa, ningún plan sorpresa bloquea flujos básicos y cada espacio se abre despejado sin cuarenta interruptores anidados en la barra lateral.',
					],
				},
				{
					id: 'rust-speed-and-memory',
					heading:
						'Escrito en Rust: respuesta instantánea y menos memoria que la app en la nube de ClickUp',
					paragraphs: [
						'ClickUp corre como una enorme aplicación web empaquetada para escritorio. Cada cambio de vista, filtro o documento pasa por peticiones de red y un motor de navegador pesado. Con carga real de trabajo, los equipos notan demoras, íconos de carga y un consumo alto de RAM.',
						'Noura está escrito de forma nativa en Rust con egui y eframe, junto con un núcleo local de voz en Rust y un índice opcional SQLite de texto completo que se reconstruye desde tus archivos. Cambiar de carpeta, filtrar tareas, buscar notas y escribir responden a velocidad nativa sin conexión y con mucha menos memoria que una suite de proyectos basada en navegador.',
						'Tanto el cliente de Noura como el servidor oficial MIT están hechos en Rust para mantener baja latencia y un uso predecible de recursos, ya sea con nuestro servicio E2EE alojado o en tu propio servidor.',
					],
					figure: {
						src: '/blog/apps/clickup.webp',
						alt: 'Espacio de ClickUp mostrando espacios, canales y una lista de tareas agrupadas por estado con vistas de Lista, Tablero y Gantt',
						caption:
							'ClickUp mostrando espacios, canales de chat y mensajes directos junto a una lista de tareas de Marketing con responsables, etiquetas, prioridades y pestañas de Tablero y Gantt.',
						width: 1920,
						height: 1280,
					},
				},
				{
					id: 'what-noura-ships',
					heading:
						'Qué incluye Noura hoy desde el primer momento',
					paragraphs: [
						'No hace falta esperar años ni conectar media docena de integraciones para sacar adelante el trabajo diario. Noura ya trae un espacio completo listo apenas lo instalas:',
					],
					bullets: [
						'Notas Markdown WYSIWYG y carpetas locales: edita Markdown con formato limpio junto a archivos PDF y archivos comunes, con identificadores estables al renombrar y compatibilidad total con VS Code o Git.',
						'Tareas y Proyectos: organiza listas de tareas, prioridades, fechas de vencimiento, filtros, resúmenes de proyecto y tableros Kanban respaldados directamente por archivos legibles.',
						'Calendario: alterna con fluidez entre cuadrículas de mes, semana y día enlazadas a tus plazos y notas del espacio.',
						'Dictado y Transcripción de reuniones: captura micrófono y audio del sistema localmente en tu laptop y guarda transcripciones Markdown buscables dentro de tu carpeta sin subir archivos a la nube.',
						'Chat de IA, Orbs y MCP: ejecuta modelos locales de Ollama sin conexión o usa tus propias claves guardadas en el llavero del sistema, automatiza resúmenes con Orbs y conecta Claude Desktop o Cursor mediante noura-mcp.',
					],
					figure: {
						src: '/screens/tasks.webp',
						alt: 'Vista nativa de Tareas de Noura mostrando tareas organizadas, estados y prioridades dentro de una carpeta de trabajo',
						caption:
							'El plugin de Tareas de Noura ofrece un gestor nativo rápido respaldado directamente por archivos Markdown en tu carpeta.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'build-any-clickup-feature',
					heading:
						'Todo es un plugin: construye cualquier flujo de ClickUp sobre Noura',
					paragraphs: [
						'ClickUp intenta incluir todas las funciones posibles para cualquier equipo dentro de una sola interfaz web rígida, llenando la pantalla de botones que ignoras mientras sigue faltando justo el flujo propio que tu equipo necesita.',
						'Noura hace la apuesta contraria. El núcleo en Rust se mantiene pequeño y concentrado en archivos, búsqueda y edición. Tareas, Proyectos, Calendario, IA, Dictado y Transcripción funcionan como plugins WebAssembly opcionales compilados como componentes WIT dentro de Wasmtime sobre un SDK público.',
						'Empieza ligero por carpeta solo con los plugins que usas hoy. Cuando tu equipo necesite otra vista de ClickUp, como tableros de velocidad de sprint, formularios de ingreso de clientes, registros de horas o tablas CRM a medida, construye o instala un plugin WebAssembly en Rust o TypeScript que dibuja controles nativos directamente sobre tu espacio Markdown.',
					],
					diagram: {
						src: '/blog/diagrams/noura-vs-clickup-workflows-es.webp',
						alt: 'Comparativa entre personalizar ClickUp mediante ClickApps globales y planes pagos frente a activar plugins WebAssembly modulares de Noura por carpeta',
						caption: 'ClickUp limita la personalización a opciones globales y planes superiores. Noura permite activar plugins por carpeta o construir los tuyos.',
						width: 1840,
						height: 820,
					},
				},
				{
					id: 'open-source-server-and-pricing',
					heading:
						'Precios claros, servidor MIT y cero medidores de créditos de IA',
					paragraphs: [
						'ClickUp ata a los equipos a una facturación por usuario que escala rápido: Core parte en $9 por usuario al mes en pago anual ($12 regular), Business parte en $17 por usuario al mes en pago anual ($25 regular, más de $2,000 al año para un equipo de 10 personas), y los planes superiores de IA llegan hasta $100 por usuario al mes en Max con créditos de IA medidos.',
						'La aplicación de escritorio de Noura es completamente gratis y de código abierto MIT en macOS, Windows y Linux. Trae tus propias claves de API o modelos locales de Ollama sin recargos por token ni bolsas artificiales de créditos.',
						'Para colaborar en equipo o sincronizar entre dispositivos, la sincronización alojada cifrada de extremo a extremo se cobra por cuenta y no por asiento: Gratis ($0/mes, 100 MB, 1 espacio, hasta 4 miembros), Standard ($4/mes anual, 1 GB, hasta 20 miembros) y Plus ($8/mes anual, 10 GB o 100 GB a $16/mes anual, 10 espacios, hasta 20 miembros). Si quieres control total de la infraestructura, autoaloja el servidor oficial MIT de Noura sobre SQLite o PostgreSQL sin costo de licencia.',
					],
				},
				{
					id: 'comparison-table',
					heading: 'Comparativa lado a lado: Noura vs. ClickUp',
					paragraphs: [
						'Así se compara Noura con ClickUp en licencia, velocidad, extensibilidad, IA, privacidad y costo para equipos.',
					],
					table: {
						headers: ['Capacidad', 'Noura', 'ClickUp'],
						rows: [
							[
								'Licencia y apertura',
								'Código abierto MIT (app de escritorio Rust + servidor oficial de sincronización)',
								'Plataforma propietaria de código cerrado en la nube',
							],
							[
								'Rendimiento y uso sin conexión',
								'Binario nativo Rust + egui; acceso instantáneo sin conexión y poca RAM',
								'Envoltorio web pesado en la nube; pantallas de carga y mayor consumo de RAM',
							],
							[
								'Almacenamiento de datos',
								'Archivos Markdown y comunes en una carpeta local que te pertenece',
								'Base de datos propietaria en la nube; exportaciones controladas por el proveedor',
							],
							[
								'Funciones integradas',
								'Notas, Tareas, Proyectos Kanban, Calendario, Dictado, Transcripción, IA, MCP',
								'Tareas, Docs, Pizarras, Chat, Metas, Registro de tiempo, Tableros',
							],
							[
								'Extensibilidad',
								'Plugins WebAssembly modulares (SDK Rust o TypeScript) con interfaz nativa',
								'ClickApps fijos más webhooks e integraciones por API externa',
							],
							[
								'IA y notas de reunión',
								'Transcripción local de reuniones e IA con claves propias u Ollama sin recargos',
								'Créditos mensuales de IA compartidos atados a planes pagos por asiento',
							],
							[
								'Privacidad y sincronización',
								'Sincronización alojada E2EE de conocimiento cero (cifra antes de subir)',
								'Almacenamiento en la nube cifrado por el proveedor en reposo y tránsito (no E2EE)',
							],
							[
								'Precio para equipos',
								'Por cuenta: Gratis ($0, hasta 4), Standard ($4/mes anual, hasta 20), Plus ($8/mes anual)',
								'Por usuario: Core $9/usuario/mes anual, Business $17/usuario/mes anual, Max $100/usuario/mes anual',
							],
							[
								'Servidor de sincronización autoalojado',
								'Servidor oficial MIT en Rust (SQLite o PostgreSQL)',
								'Ninguno (solo nube alojada)',
							],
							[
								'Plataformas',
								'macOS, Windows, Linux (móvil en plan)',
								'Web, macOS, Windows, Linux, iOS, Android',
							],
						],
					},
				},
				{
					id: 'tradeoffs-and-try',
					heading: 'Empieza con tu primera carpeta de proyecto en dos minutos',
					paragraphs: [
						'ClickUp sigue encajando en organizaciones que hoy necesitan acceso desde el navegador, aplicaciones móviles, gráficos Gantt de recursos o SSO SAML mientras Noura avanza en 0.4.x sobre macOS, Windows y Linux.',
						'Para equipos cansados de suites de proyectos lentas en la nube y facturas por asiento, descarga Noura gratis, apúntalo a una carpeta real de proyecto, activa Tareas, Proyectos Kanban y Calendario, y construye solo los plugins a medida que tu equipo necesite.',
					],
				},
			],
			takeaways: [
				'Alternativa de código abierto bajo licencia MIT a ClickUp escrita en Rust tanto en la app de escritorio como en el servidor de sincronización.',
				'Incluye hoy Notas, Tareas, Proyectos Kanban, Calendario, Dictado local, Transcripción, IA y MCP.',
				'Crea vistas propias estilo ClickUp en WebAssembly con Rust o TypeScript y sin precios por asiento.',
			],
			relatedLinks: [
				{ label: 'Explorar Proyectos', href: '/es/product/projects/' },
				{ label: 'SDK de plugins WebAssembly', href: '/es/product/plugins/' },
				{ label: 'Guía para proyectos de equipo', href: '/es/solutions/team-projects/' },
			],
			faqs: [
				{
					question:
						'¿Noura es realmente una alternativa gratis y de código abierto a ClickUp?',
					answer:
						'Sí. Tanto la aplicación de escritorio de Noura como el servidor oficial de sincronización se publican bajo licencia MIT. La aplicación de escritorio es gratis para siempre sin cuenta obligatoria, la sincronización E2EE alojada empieza gratis para hasta 4 miembros y puedes autoalojar el servidor por $0.',
				},
				{
					question:
						'¿Qué tan rápido es Noura comparado con ClickUp?',
					answer:
						'ClickUp es una aplicación web en la nube empaquetada para escritorio, así que abrir vistas y filtrar tareas pasa por ida y vuelta de red y el consumo de memoria del navegador. Noura se compila de forma nativa en Rust con egui y busca directamente en archivos locales en disco, con respuesta instantánea y menor uso de RAM.',
				},
				{
					question:
						'¿Qué pasa si a Noura le falta una vista o un campo de ClickUp que mi equipo necesita?',
					answer:
						'Cada flujo principal en Noura funciona como un plugin WebAssembly sobre el SDK público en Rust y TypeScript. Los equipos y desarrolladores de la comunidad pueden crear seguidores, tableros de sprint, registros de tiempo o vistas a medida con controles nativos de escritorio sobre los archivos Markdown del espacio.',
				},
				{
					question:
						'¿Noura limita las funciones de IA con cuotas mensuales de créditos como ClickUp?',
					answer:
						'No. El dictado por voz local y la transcripción local de reuniones corren gratis en tu equipo, y el chat de IA o los Orbs se conectan directamente a tus propias claves de API o a modelos locales de Ollama sin recargos ni topes de créditos.',
				},
				{
					question:
						'¿Puede un equipo de 10 o 20 personas pasarse desde ClickUp sin pagar por asiento?',
					answer:
						'Sí. La sincronización alojada de Noura cobra por cuenta propietaria y no por asiento: Gratis cubre hasta 4 miembros, y Standard ($4/mes anual) y Plus ($8/mes anual) incluyen hasta 20 miembros por espacio de trabajo.',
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
				src: '/blog/noura-for-linux.webp',
				alt: 'Noura for Linux desktop packages including AppImage, Arch, .deb, and .rpm built in Rust for Wayland and X11',
				caption:
					'Noura builds to a native MIT-licensed Rust binary on Linux and works directly on a normal folder of Markdown files.',
				width: 1200,
				height: 630,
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
					diagram: {
						src: '/blog/diagrams/noura-for-linux-stack-en.webp',
						alt: 'Comparison of a four-app Linux workaround stack versus a single native Rust and MIT Noura binary',
						caption: 'Noura replaces a patchwork of separate Linux note, task, calendar, and sync tools with one native Rust binary and plain Markdown files.',
						width: 1840,
						height: 820,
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
				src: '/blog/noura-for-linux.webp',
				alt: 'Paquets Linux de Noura incluant AppImage, Arch, .deb et .rpm compilés en Rust pour Wayland et X11',
				caption:
					'Noura est un binaire Rust natif sous licence MIT qui travaille directement sur un répertoire Linux de fichiers Markdown ordinaires.',
				width: 1200,
				height: 630,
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
					diagram: {
						src: '/blog/diagrams/noura-for-linux-stack-fr.webp',
						alt: 'Comparatif entre une pile Linux de quatre outils séparés et le binaire natif Rust sous licence MIT de Noura',
						caption: 'Noura rassemble notes, tâches, calendrier et synchronisation dans un seul binaire natif Rust sur des fichiers Markdown ordinaires.',
						width: 1840,
						height: 820,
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
		es: {
			slug: 'noura-for-linux',
			title:
				'Por qué creamos una app de notas, tareas y calendario de código abierto para Linux',
			metaTitle: 'Notas, tareas y calendario de código abierto para Linux | Noura',
			description:
				'Descubre por qué Noura nació en Linux: carpetas Markdown simples, Tareas y Calendario nativos gratis en Rust rápido, licencia MIT y sincronización E2EE.',
			category: 'Historia',
			publishedAt: '2026-12-07',
			updatedAt: '2026-12-07',
			publishedLabel: '7 de diciembre de 2026',
			readingTime: '7 min de lectura',
			author: 'Equipo de Noura',
			lead: 'Linux tiene editores de texto y terminales excelentes, pero encontrar una sola app gratis y de código abierto bajo licencia MIT con carpetas Markdown simples, Tareas nativas y un Calendario real parecía imposible. Noura nació en Linux para cerrar ese vacío en Linux, macOS, Windows y futuro móvil.',
			heroVisual: {
				src: '/blog/noura-for-linux.webp',
				alt: 'Paquetes de escritorio de Noura para Linux incluyendo AppImage, Arch, .deb y .rpm compilados en Rust para Wayland y X11',
				caption:
					'Noura se compila en un binario nativo de Rust bajo licencia MIT para Linux y trabaja directamente sobre una carpeta normal de archivos Markdown.',
				width: 1200,
				height: 630,
			},
			sections: [
				{
					id: 'linux-origin',
					heading: 'Por qué Linux necesitaba un espacio todo en uno basado en carpetas',
					paragraphs: [
						'Noura surgió de una frustración muy concreta trabajando a diario en Linux: quería la carpeta de archivos Markdown simples de Obsidian combinada con tareas reales y un calendario integrados, bajo una licencia de código abierto y con sincronización limpia entre mi estación de trabajo Linux, mi Mac y mi teléfono.',
						'En Linux, cada alternativa dejaba un hueco incómodo. Obsidian te da archivos Markdown limpios, pero la aplicación y su servidor de sincronización son de código cerrado y gestionar tareas o calendarios exige apilar plugins comunitarios frágiles. Otras herramientas guardan las notas dentro de tablas SQLite en lugar de archivos visibles, corren dentro de envoltorios Electron pesados o imponen un modelo de esquema jerárquico.',
						'Mientras tanto, simplemente no existía una experiencia nativa, rápida y gratis en Linux para tareas y calendario junto a notas Markdown. Esa pieza faltante se convirtió en el plano de Noura.',
					],
				},
				{
					id: 'built-the-linux-way',
					heading: 'Hecho a la manera de Linux: Rust nativo, código MIT y archivos simples',
					paragraphs: [
						'A quienes usan Linux les importa qué corre en su hardware y qué toca sus archivos. Noura se compila en un binario nativo de Rust renderizado con egui y eframe, logrando un arranque ágil y un consumo de RAM muy inferior al de los espacios envueltos en navegador.',
						'Cada nota, tarea, resumen de proyecto, entrada de calendario y transcripción vive dentro de un directorio normal en disco. Edita cualquier archivo Markdown en Neovim, Helix, Emacs o VS Code mientras Noura recarga los cambios externos con seguridad y deja los archivos sin cambios idénticos byte a byte. Borra todos los archivos caché index.sqlite cuando quieras y Noura reconstruye el índice directo desde el disco.',
						'Incluso los módulos de trabajo (Tareas, Proyectos Kanban, Calendario, Dictado, Transcripción de reuniones, IA y MCP) son plugins WebAssembly modulares sobre un SDK bajo licencia MIT que puedes inspeccionar, desactivar por carpeta o ampliar en Rust y TypeScript.',
					],
					figure: {
						src: '/screens/calendar.webp',
						alt: 'Cuadrícula nativa de Calendario y Tareas de Noura sincronizada desde archivos Markdown simples en escritorio',
						caption:
							'Noura trae una interfaz nativa y gratis de Calendario y Tareas en Linux sin depender de plataformas propietarias en la nube.',
						width: 2400,
						height: 1560,
					},
				},
				{
					id: 'free-tasks-calendar-sync',
					heading: 'Tareas y calendario gratis en Linux, con sincronización MIT entre dispositivos',
					paragraphs: [
						'Tener un flujo de trabajo ordenado en Linux no debería exigir una suscripción solo para ver un calendario semanal o seguir tareas personales. Todo dentro de la aplicación de escritorio de Noura (editor Markdown, Tareas, Proyectos, Calendario, Dictado local, Transcripción local de reuniones, IA con claves propias u Ollama y noura-mcp) es gratis para siempre bajo licencia MIT.',
						'Cuando quieres moverte sin fricciones entre una PC con Linux, una laptop Mac y otros equipos, Noura incluye un plan Gratis alojado de sincronización cifrada de extremo a extremo (100 MB, 1 espacio de trabajo, dispositivos ilimitados, hasta 4 miembros). Standard ($4/mes anual) y Plus ($8/mes anual) amplían la cuota cifrada.',
						'¿Prefieres correr la sincronización en tu propio servidor Linux o homelab? El servidor oficial MIT se compila en Rust y funciona sobre SQLite o PostgreSQL sin costo de licencia.',
					],
					diagram: {
						src: '/blog/diagrams/noura-for-linux-stack-es.webp',
						alt: 'Comparativa entre un conjunto de cuatro aplicaciones separadas en Linux frente a un solo binario nativo de Noura en Rust bajo licencia MIT',
						caption: 'Noura reemplaza un parche de herramientas separadas de notas, tareas, calendario y sincronización en Linux con un solo binario nativo en Rust y archivos Markdown simples.',
						width: 1840,
						height: 820,
					},
				},
				{
					id: 'linux-comparison',
					heading: 'Noura en Linux frente al parche habitual de herramientas',
					paragraphs: [
						'Así se compara Noura frente a unir herramientas separadas en un escritorio Linux.',
					],
					table: {
						headers: ['Capacidad', 'Noura en Linux', 'Parche habitual en Linux'],
						rows: [
							[
								'Licencia',
								'Código abierto MIT (app de escritorio + servidor oficial de sincronización)',
								'Mixta; las bóvedas más populares suelen ser de código cerrado',
							],
							[
								'Entorno y memoria',
								'Binario nativo Rust + egui; poca RAM y arranque en frío rápido',
								'Múltiples ventanas Electron y servicios en segundo plano',
							],
							[
								'Tareas y Calendario',
								'Plugins integrados gratis de Tareas Kanban, Proyectos y Calendario',
								'Apps de escritorio separadas o bloques de consulta frágiles en Markdown',
							],
							[
								'Propiedad de archivos',
								'Archivos Markdown y comunes en una carpeta normal',
								'Repartidos entre bases SQLite, calendarios ICS y bóvedas',
							],
							[
								'Sincronización entre dispositivos',
								'Plan Gratis E2EE de 100 MB o servidor oficial MIT autoalojado en Rust',
								'Sincronización propietaria paga o espejos de archivos propensos a conflictos',
							],
							[
								'Voz e IA',
								'Voz a texto local, Ollama en equipo, claves propias y MCP integrado',
								'Scripts sueltos o envoltorios dependientes de la nube',
							],
						],
					},
				},
				{
					id: 'linux-quickstart',
					heading: 'Empieza en Linux en dos minutos',
					paragraphs: [
						'Descarga el paquete nativo para Linux (o compila directo desde el repositorio MIT con Rust y wasm32-wasip2), apunta Noura a cualquier carpeta Markdown de tu directorio personal, activa Tareas, Proyectos y Calendario en Ajustes > Complementos y conecta otra máquina con la sincronización E2EE Gratis o tu propio servidor. Los clientes móviles siguen planificados en la hoja de ruta sobre nuestro motor central en Rust.',
					],
				},
			],
			takeaways: [
				'Creado en Linux para unir carpetas Markdown simples con Tareas y Calendario nativos gratis.',
				'Compilado de forma nativa en Rust con código abierto MIT desde la app de escritorio hasta el servidor de sincronización.',
				'Sincroniza entre Linux, macOS y Windows gratis hasta 100 MB, o se autoaloja en SQLite o PostgreSQL.',
			],
			relatedLinks: [
				{ label: 'Guía de Noura para Linux', href: '/es/solutions/linux/' },
				{ label: 'Explorar Calendario', href: '/es/product/calendar/' },
				{ label: 'Autoalojamiento y precios', href: '/es/pricing/' },
			],
			faqs: [
				{
					question: '¿Toda la aplicación de Noura es de código abierto en Linux?',
					answer:
						'Sí. El cliente de escritorio en Rust, las crates del formato de espacio, los plugins WebAssembly oficiales, los SDK y el servidor oficial de sincronización tienen licencia MIT en GitHub.',
				},
				{
					question: '¿Tareas y Calendario son completamente gratis en Linux?',
					answer:
						'Sí. Notas Markdown, Tareas, Proyectos, Calendario, dictado por voz local, transcripción local de reuniones, IA con Ollama y el servidor MCP son 100 % gratis en la aplicación de escritorio.',
				},
				{
					question: '¿Puedo sincronizar entre mi PC Linux, mi Mac y futuros dispositivos móviles?',
					answer:
						'Sí. Hoy Noura sincroniza sin problemas entre Linux, macOS y Windows con nuestro plan Gratis E2EE de 100 MB, los planes pagos Standard y Plus o tu servidor MIT autoalojado, con clientes móviles en la hoja de ruta.',
				},
				{
					question: '¿Puedo seguir usando Neovim, Vim o Git en la misma carpeta?',
					answer:
						'Sí. Noura trata los archivos en disco como la fuente canónica de verdad, observa cambios externos de forma segura y mantiene los archivos Markdown sin cambios idénticos byte a byte.',
				},
				{
					question: '¿Puedo autoalojar la sincronización de Noura en mi homelab Linux o VPS?',
					answer:
						'Sí. Ejecuta nuestra crate sync-server bajo licencia MIT con SQLite para instalaciones simples o con PostgreSQL para despliegues más grandes; el servidor solo guarda datos cifrados.',
				},
			],
		},
	},
};
