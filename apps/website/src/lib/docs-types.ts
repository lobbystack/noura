export type DocTab =
	'getting-started' | 'guide' | 'plugins' | 'self-hosting' | 'developers';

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
		label: 'Getting Started',
		basePath: '/docs/getting-started/quickstart/',
		description:
			'Install Noura, open your first folder, and set up optional sync.',
	},
	{
		id: 'guide',
		label: 'Using Noura',
		basePath: '/docs/guide/notes-and-markdown/',
		description:
			'Notes, tasks, projects, calendar, voice, AI, and device settings.',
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
		id: 'developers',
		label: 'Developers',
		basePath: '/docs/developers/mcp-server/',
		description:
			'Connect MCP clients, read the file format, and review architecture.',
	},
];

export const DOC_THEME_STORAGE_KEY = 'noura-docs-theme';

export const POPULAR_DOC_SLUGS: ReadonlyArray<string> = [
	'getting-started/quickstart',
	'guide/notes-and-markdown',
	'guide/ai-and-orbs',
	'plugins/overview',
	'plugins/build',
	'self-hosting/overview',
	'developers/mcp-server',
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
	return pathname === '/docs' || pathname.startsWith('/docs/');
}
