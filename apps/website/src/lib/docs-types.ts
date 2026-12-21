export type DocLocale = 'en' | 'fr' | 'es';

export type DocTab =
	'getting-started' | 'guide' | 'plugins' | 'self-hosting' | 'reference';

export type ContentType =
	| 'Landing'
	| 'Tutorial'
	| 'How-to'
	| 'Reference'
	| 'Conceptual'
	| 'Troubleshooting';

export interface DocTabInfo {
	id: DocTab;
	label: string;
	basePath: string;
	description: string;
}

export const DOC_TABS: ReadonlyArray<DocTabInfo> = [
	{
		id: 'getting-started',
		label: 'Get Started',
		basePath: '/docs/getting-started/what-is-noura/',
		description:
			'Install Noura, open your first folder, and understand the workspace model.',
	},
	{
		id: 'guide',
		label: 'Using Noura',
		basePath: '/docs/guide/notes-and-markdown/',
		description:
			'Notes, files, tasks, projects, calendar, voice, AI, Orbs, sync, and sharing.',
	},
	{
		id: 'plugins',
		label: 'Plugins',
		basePath: '/docs/plugins/overview/',
		description: 'Understand, manage, and build sandboxed WebAssembly plugins.',
	},
	{
		id: 'self-hosting',
		label: 'Self-Hosting',
		basePath: '/docs/self-hosting/overview/',
		description: 'Run your own encrypted sync server on SQLite or PostgreSQL.',
	},
	{
		id: 'reference',
		label: 'Reference & Help',
		basePath: '/docs/reference/workspace-format/',
		description:
			'Workspace format specification, architecture, security, and troubleshooting.',
	},
];

export const DOC_TABS_FR: ReadonlyArray<DocTabInfo> = [
	{
		id: 'getting-started',
		label: 'Premiers pas',
		basePath: '/fr/docs/getting-started/what-is-noura/',
		description:
			'Installez Noura, ouvrez votre premier dossier et découvrez le fonctionnement de l’espace de travail.',
	},
	{
		id: 'guide',
		label: 'Utiliser Noura',
		basePath: '/fr/docs/guide/notes-and-markdown/',
		description:
			'Notes, fichiers, tâches, projets, calendrier, voix, IA, Orbs, synchronisation et partage.',
	},
	{
		id: 'plugins',
		label: 'Extensions',
		basePath: '/fr/docs/plugins/overview/',
		description:
			'Comprenez, gérez et créez des extensions WebAssembly isolées.',
	},
	{
		id: 'self-hosting',
		label: 'Auto-hébergement',
		basePath: '/fr/docs/self-hosting/overview/',
		description:
			'Faites tourner votre propre serveur de synchronisation chiffrée avec SQLite ou PostgreSQL.',
	},
	{
		id: 'reference',
		label: 'Référence et aide',
		basePath: '/fr/docs/reference/workspace-format/',
		description:
			'Spécification du format de l’espace de travail, architecture, sécurité et dépannage.',
	},
];

export const DOC_TABS_ES: ReadonlyArray<DocTabInfo> = [
	{
		id: 'getting-started',
		label: 'Primeros pasos',
		basePath: '/es/docs/getting-started/what-is-noura/',
		description:
			'Instala Noura, abre tu primera carpeta y conoce cómo funciona el espacio de trabajo.',
	},
	{
		id: 'guide',
		label: 'Uso de Noura',
		basePath: '/es/docs/guide/notes-and-markdown/',
		description:
			'Notas, archivos, tareas, proyectos, calendario, voz, IA, Orbs, sincronización y permisos.',
	},
	{
		id: 'plugins',
		label: 'Plugins',
		basePath: '/es/docs/plugins/overview/',
		description: 'Entiende, gestiona y crea plugins WebAssembly aislados.',
	},
	{
		id: 'self-hosting',
		label: 'Autoalojamiento',
		basePath: '/es/docs/self-hosting/overview/',
		description:
			'Ejecuta tu propio servidor de sincronización cifrada con SQLite o PostgreSQL.',
	},
	{
		id: 'reference',
		label: 'Referencia y ayuda',
		basePath: '/es/docs/reference/workspace-format/',
		description:
			'Formato del espacio de trabajo, arquitectura, seguridad y solución de problemas.',
	},
];

export const DOC_TABS_BY_LOCALE: Record<DocLocale, ReadonlyArray<DocTabInfo>> = {
	en: DOC_TABS,
	fr: DOC_TABS_FR,
	es: DOC_TABS_ES,
};

export const DOC_CONTENT_TYPE_LABELS: Record<
	DocLocale,
	Record<ContentType, string>
> = {
	en: {
		Landing: 'Landing',
		Tutorial: 'Tutorial',
		'How-to': 'How-to',
		Reference: 'Reference',
		Conceptual: 'Conceptual',
		Troubleshooting: 'Troubleshooting',
	},
	fr: {
		Landing: 'Accueil',
		Tutorial: 'Tutoriel',
		'How-to': 'Guide pratique',
		Reference: 'Référence',
		Conceptual: 'Concepts',
		Troubleshooting: 'Dépannage',
	},
	es: {
		Landing: 'Inicio',
		Tutorial: 'Tutorial',
		'How-to': 'Guía práctica',
		Reference: 'Referencia',
		Conceptual: 'Conceptos',
		Troubleshooting: 'Solución de problemas',
	},
};

export const DOC_ROOT_LABELS: Record<DocLocale, string> = {
	en: 'Docs',
	fr: 'Documentation',
	es: 'Documentación',
};

export function docsBasePath(locale: DocLocale = 'en'): string {
	if (locale === 'fr') return '/fr/docs/';
	if (locale === 'es') return '/es/docs/';
	return '/docs/';
}

export const DOC_THEME_STORAGE_KEY = 'noura-docs-theme';

export const POPULAR_DOC_SLUGS: ReadonlyArray<string> = [
	'getting-started/quickstart',
	'guide/notes-and-markdown',
	'guide/tasks',
	'guide/ai-chat',
	'plugins/overview',
	'self-hosting/overview',
];

export interface DocHeading {
	depth: 2 | 3;
	id: string;
	text: string;
}

export interface DocMeta {
	slug: string;
	href: string;
	rawHref: string;
	title: string;
	navLabel: string;
	description: string;
	tab: DocTab;
	group: string;
	order: number;
	contentType: ContentType;
	sourcePath: string;
	githubEditUrl: string;
}

export interface DocLink {
	title: string;
	navLabel: string;
	href: string;
	group: string;
}

export interface SidebarItem {
	slug: string;
	href: string;
	title: string;
	navLabel: string;
	contentType: ContentType;
	order: number;
}

export interface SidebarGroup {
	label: string;
	items: SidebarItem[];
}

export interface TabNav {
	id: DocTab;
	label: string;
	href: string;
	description: string;
	hasDocs: boolean;
	groups: SidebarGroup[];
}

export interface BreadcrumbItem {
	label: string;
	href: string;
}

export interface RenderedDoc extends DocMeta {
	html: string;
	headings: DocHeading[];
	rawBody: string;
	rawMarkdown: string;
	readingMinutes: number;
	breadcrumbs: BreadcrumbItem[];
	prev: DocLink | null;
	next: DocLink | null;
}

export interface SearchEntry {
	slug: string;
	href: string;
	title: string;
	navLabel: string;
	tab: DocTab;
	tabLabel: string;
	group: string;
	contentType: ContentType;
	description: string;
	headings: string[];
	excerpt: string;
}

export interface PopularGuide {
	title: string;
	description: string;
	href: string;
	tabLabel: string;
	contentType: ContentType;
}

export function isDocsPath(pathname: string): boolean {
	return (
		pathname === '/docs' ||
		pathname.startsWith('/docs/') ||
		pathname === '/fr/docs' ||
		pathname.startsWith('/fr/docs/') ||
		pathname === '/es/docs' ||
		pathname.startsWith('/es/docs/')
	);
}
