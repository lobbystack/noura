import { Marked, type Token, type Tokens } from 'marked';
import { createHighlighter, type Highlighter } from 'shiki';
import { parse as parseYaml } from 'yaml';
import {
	DOC_TABS,
	POPULAR_DOC_SLUGS,
	type BreadcrumbItem,
	type ContentType,
	type DocHeading,
	type DocLink,
	type DocMeta,
	type DocTab,
	type PopularGuide,
	type RenderedDoc,
	type SearchEntry,
	type SidebarGroup,
	type SidebarItem,
	type TabNav,
} from '$lib/docs-types';
import { siteConfig } from '$lib/site-config';

const RAW_DOCS = import.meta.glob('/src/content/docs/**/*.md', {
	query: '?raw',
	import: 'default',
	eager: true,
}) as Record<string, string>;

const VALID_TABS = new Set<DocTab>(DOC_TABS.map((t) => t.id));
const VALID_CONTENT_TYPES = new Set<ContentType>([
	'Landing',
	'Tutorial',
	'How-to',
	'Reference',
	'Conceptual',
	'Troubleshooting',
]);

const TAB_LABELS = new Map<DocTab, string>(
	DOC_TABS.map((tab) => [tab.id, tab.label]),
);

const SHIKI_LANGS = [
	'bash',
	'sh',
	'zsh',
	'rust',
	'toml',
	'yaml',
	'json',
	'jsonc',
	'typescript',
	'ts',
	'javascript',
	'js',
	'markdown',
	'md',
	'sql',
	'html',
	'css',
	'svelte',
	'diff',
	'dockerfile',
	'ini',
	'xml',
	'python',
	'powershell',
] as const;

const SHIKI_LANG_SET = new Set<string>(SHIKI_LANGS);

const LANG_ALIASES: Record<string, string> = {
	shell: 'bash',
	console: 'bash',
	env: 'bash',
	dotenv: 'bash',
	yml: 'yaml',
	rs: 'rust',
	wit: 'rust',
	jsx: 'javascript',
	tsx: 'typescript',
	mjs: 'javascript',
	cjs: 'javascript',
	mts: 'typescript',
	cts: 'typescript',
	nginx: 'ini',
	caddy: 'ini',
	systemd: 'ini',
	conf: 'ini',
	cfg: 'ini',
	docker: 'dockerfile',
	ps1: 'powershell',
	py: 'python',
	svg: 'xml',
	plaintext: 'text',
	txt: 'text',
	plain: 'text',
	http: 'text',
};

const CALLOUT_META: Record<
	string,
	{ className: string; label: string; icon: string }
> = {
	NOTE: {
		className: 'docs-callout-note',
		label: 'Note',
		icon: '<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 16v-4"/><path d="M12 8h.01"/></svg>',
	},
	TIP: {
		className: 'docs-callout-tip',
		label: 'Tip',
		icon: '<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M15 14c.2-1 .7-1.7 1.5-2.5 1-.9 1.5-2.2 1.5-3.5A6 6 0 0 0 6 8c0 1 .2 2.2 1.5 3.5.7.7 1.3 1.5 1.5 2.5"/><path d="M9 18h6"/><path d="M10 22h4"/></svg>',
	},
	IMPORTANT: {
		className: 'docs-callout-important',
		label: 'Important',
		icon: '<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M12 8v4"/><path d="M12 16h.01"/></svg>',
	},
	WARNING: {
		className: 'docs-callout-warning',
		label: 'Warning',
		icon: '<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/></svg>',
	},
	CAUTION: {
		className: 'docs-callout-caution',
		label: 'Caution',
		icon: '<svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 16h.01"/><path d="M12 8v4"/><path d="M15.312 2a2 2 0 0 1 1.414.586l4.688 4.688A2 2 0 0 1 22 8.688v6.624a2 2 0 0 1-.586 1.414l-4.688 4.688a2 2 0 0 1-1.414.586H8.688a2 2 0 0 1-1.414-.586l-4.688-4.688A2 2 0 0 1 2 15.312V8.688a2 2 0 0 1 .586-1.414l4.688-4.688A2 2 0 0 1 8.688 2z"/></svg>',
	},
};

const COPY_ICON =
	'<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></svg>';

const CHECK_ICON =
	'<svg viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 6 9 17l-5-5"/></svg>';

interface ParsedSource {
	meta: DocMeta;
	body: string;
	rawMarkdown: string;
}

let highlighterPromise: Promise<Highlighter> | null = null;
let parsedSourcesCache: Map<string, ParsedSource> | null = null;
let renderedCache: Map<string, RenderedDoc> | null = null;

function getHighlighter(): Promise<Highlighter> {
	if (!highlighterPromise) {
		highlighterPromise = createHighlighter({
			themes: ['github-light-default', 'github-dark-default'],
			langs: [...SHIKI_LANGS],
		});
	}
	return highlighterPromise;
}

function escapeHtml(value: string): string {
	return value
		.replace(/&/g, '&amp;')
		.replace(/</g, '&lt;')
		.replace(/>/g, '&gt;')
		.replace(/"/g, '&quot;')
		.replace(/'/g, '&#39;');
}

function decodeHtmlEntities(value: string): string {
	return value
		.replace(/&amp;/g, '&')
		.replace(/&lt;/g, '<')
		.replace(/&gt;/g, '>')
		.replace(/&quot;/g, '"')
		.replace(/&#39;/g, "'")
		.replace(/&nbsp;/g, ' ');
}

function stripTags(value: string): string {
	return decodeHtmlEntities(value.replace(/<[^>]+>/g, '')).trim();
}

function slugifyHeading(text: string): string {
	const cleaned = text
		.toLowerCase()
		.normalize('NFKD')
		.replace(/[\u0300-\u036f]/g, '')
		.replace(/[^a-z0-9\s-]/g, '')
		.trim()
		.replace(/\s+/g, '-')
		.replace(/-+/g, '-');
	return cleaned || 'section';
}

function normalizeLanguage(raw?: string): { display: string; shiki: string } {
	const token = (raw ?? '').trim().split(/\s+/)[0]?.toLowerCase() ?? '';
	if (!token) return { display: 'text', shiki: 'text' };
	const mapped = LANG_ALIASES[token] ?? token;
	const shiki = SHIKI_LANG_SET.has(mapped) ? mapped : 'text';
	return { display: token, shiki };
}

function filePathToSlug(filePath: string): string {
	const relative = filePath
		.replace(/^\/src\/content\/docs\//, '')
		.replace(/\.md$/, '');
	if (relative === 'index') return '';
	if (relative.endsWith('/index')) return relative.slice(0, -'/index'.length);
	return relative;
}

export function docHref(slug: string): string {
	return slug === '' ? '/docs/' : `/docs/${slug}/`;
}

export function docRawHref(slug: string): string {
	return slug === '' ? '/docs/raw/index.txt' : `/docs/raw/${slug}.txt`;
}

function titleFromSlug(slug: string): string {
	if (!slug) return 'Documentation';
	const leaf = slug.split('/').pop() ?? slug;
	return leaf
		.split('-')
		.filter(Boolean)
		.map((part) => part.charAt(0).toUpperCase() + part.slice(1))
		.join(' ');
}

function parseFrontmatter(raw: string): {
	data: Record<string, unknown>;
	body: string;
} {
	const match = raw.match(/^---\r?\n([\s\S]*?)\r?\n---(?:\r?\n|$)/);
	if (!match) return { data: {}, body: raw };
	const parsed = parseYaml(match[1]);
	const data =
		parsed && typeof parsed === 'object' && !Array.isArray(parsed)
			? (parsed as Record<string, unknown>)
			: {};
	return { data, body: raw.slice(match[0].length) };
}

function stripLeadingH1(body: string): {
	body: string;
	extractedTitle?: string;
} {
	const match = body.match(/^\s*#[ \t]+([^\r\n]+)(?:\r?\n|$)/);
	if (!match) return { body };
	return {
		body: body.slice(match[0].length).replace(/^\r?\n+/, ''),
		extractedTitle: match[1].trim(),
	};
}

function inferTab(slug: string, rawTab: unknown): DocTab {
	if (typeof rawTab === 'string' && VALID_TABS.has(rawTab as DocTab)) {
		return rawTab as DocTab;
	}
	const firstSegment = slug.split('/')[0];
	if (VALID_TABS.has(firstSegment as DocTab)) {
		return firstSegment as DocTab;
	}
	return 'getting-started';
}

function inferContentType(slug: string, rawType: unknown): ContentType {
	if (
		typeof rawType === 'string' &&
		VALID_CONTENT_TYPES.has(rawType as ContentType)
	) {
		return rawType as ContentType;
	}
	return slug === '' ? 'Landing' : 'Reference';
}

function readSources(): Map<string, ParsedSource> {
	if (parsedSourcesCache) return parsedSourcesCache;

	const sources = new Map<string, ParsedSource>();
	for (const [filePath, rawMarkdown] of Object.entries(RAW_DOCS)) {
		const slug = filePathToSlug(filePath);
		const { data, body } = parseFrontmatter(rawMarkdown);
		const h1 = stripLeadingH1(body);
		const title =
			typeof data.title === 'string' && data.title.trim()
				? data.title.trim()
				: h1.extractedTitle || titleFromSlug(slug);
		const navLabel =
			typeof data.navLabel === 'string' && data.navLabel.trim()
				? data.navLabel.trim()
				: typeof data.nav_label === 'string' && data.nav_label.trim()
					? data.nav_label.trim()
					: title;
		const description =
			typeof data.description === 'string' ? data.description.trim() : '';
		const tab = inferTab(slug, data.tab);
		const group =
			typeof data.group === 'string' && data.group.trim()
				? data.group.trim()
				: 'Overview';
		const order =
			typeof data.order === 'number' && Number.isFinite(data.order)
				? data.order
				: 999;
		const contentType = inferContentType(
			slug,
			data.contentType ?? data.content_type,
		);
		const sourcePath = `apps/website${filePath}`;

		sources.set(slug, {
			meta: {
				slug,
				href: docHref(slug),
				rawHref: docRawHref(slug),
				title,
				navLabel,
				description,
				tab,
				group,
				order,
				contentType,
				sourcePath,
				githubEditUrl: `${siteConfig.githubUrl}/edit/main/${sourcePath}`,
			},
			body: h1.body,
			rawMarkdown,
		});
	}

	parsedSourcesCache = sources;
	return sources;
}

function toPlainText(markdown: string): string {
	return markdown
		.replace(/^([ \t]*)(`{3,}|~{3,})[^\n]*\n[\s\S]*?\n\1\2[ \t]*$/gm, ' ')
		.replace(/`([^`\n]+)`/g, '$1')
		.replace(/!\[([^\]]*)\]\([^)]+\)/g, '$1')
		.replace(/\[([^\]]+)\]\([^)]+\)/g, '$1')
		.replace(/<[^>]+>/g, ' ')
		.replace(/^\s*>\s*\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*/gim, '')
		.replace(/^\s*>\s?/gm, '')
		.replace(/^\s*#{1,6}\s+/gm, '')
		.replace(/^\s*\|?(?:\s*:?-{2,}:?\s*\|)+\s*(?::?-{2,}:?\s*)?$/gm, ' ')
		.replace(/\|/g, ' ')
		.replace(/^\s*[-*+]\s+/gm, '')
		.replace(/^\s*\d+\.\s+/gm, '')
		.replace(/[*_~]+/g, '')
		.replace(/\s+/g, ' ')
		.trim();
}

function estimateReadingMinutes(markdown: string): number {
	const words = toPlainText(markdown).split(/\s+/).filter(Boolean).length;
	return Math.max(1, Math.round(words / 220));
}

function stripCalloutMarker(tokens: Token[]): {
	type: string;
	bodyTokens: Token[];
} | null {
	const first = tokens[0];
	if (!first || first.type !== 'paragraph') return null;
	const para = first as Tokens.Paragraph;
	const match = para.raw.match(
		/^\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\](?:[ \t]*\r?\n)?([\s\S]*)$/i,
	);
	if (!match) return null;

	const type = match[1].toUpperCase();
	const remainder = match[2].trim();
	const rest = tokens.slice(1);
	if (!remainder) {
		return { type, bodyTokens: rest };
	}

	// Re-tokenize paragraph remainder so inline markup stays intact.
	const marker = new Marked({ gfm: true, breaks: false });
	const firstTokens = marker.lexer(remainder);
	return { type, bodyTokens: [...firstTokens, ...rest] };
}

function renderMarkdown(
	body: string,
	highlighter: Highlighter,
): { html: string; headings: DocHeading[] } {
	const headings: DocHeading[] = [];
	const usedIds = new Map<string, number>();

	const nextId = (text: string): string => {
		const base = slugifyHeading(text);
		const seen = usedIds.get(base) ?? 0;
		usedIds.set(base, seen + 1);
		return seen === 0 ? base : `${base}-${seen + 1}`;
	};

	const instance = new Marked({ gfm: true, breaks: false });
	instance.use({
		renderer: {
			heading({ tokens, depth }: Tokens.Heading) {
				const inner = this.parser.parseInline(tokens);
				const plain = stripTags(inner);
				if (depth === 2 || depth === 3) {
					const id = nextId(plain);
					headings.push({ depth, id, text: plain });
					return `<h${depth} id="${escapeHtml(id)}"><span>${inner}</span><a class="docs-heading-anchor" href="#${escapeHtml(id)}" aria-label="Link to ${escapeHtml(plain)}">#</a></h${depth}>\n`;
				}
				return `<h${depth}>${inner}</h${depth}>\n`;
			},
			code({ text, lang }: Tokens.Code) {
				const { display, shiki } = normalizeLanguage(lang);
				const highlighted = highlighter.codeToHtml(text, {
					lang: shiki,
					themes: {
						light: 'github-light-default',
						dark: 'github-dark-default',
					},
					defaultColor: false,
				});
				return [
					`<div class="docs-code-block" data-lang="${escapeHtml(display)}" data-code="${escapeHtml(text)}">`,
					`<div class="docs-code-header">`,
					`<span class="docs-code-lang">${escapeHtml(display)}</span>`,
					`<button type="button" class="docs-copy-btn" data-copy-code aria-label="Copy code">`,
					`<span class="docs-copy-icon docs-copy-icon-default">${COPY_ICON}</span>`,
					`<span class="docs-copy-icon docs-copy-icon-done">${CHECK_ICON}</span>`,
					`<span class="docs-copy-label">Copy</span>`,
					`</button>`,
					`</div>`,
					`<div class="docs-code-body">${highlighted}</div>`,
					`</div>\n`,
				].join('');
			},
			blockquote({ tokens }: Tokens.Blockquote) {
				const callout = stripCalloutMarker(tokens);
				if (callout) {
					const meta = CALLOUT_META[callout.type];
					const inner = this.parser.parse(callout.bodyTokens);
					return [
						`<aside class="docs-callout ${meta.className}" role="note">`,
						`<div class="docs-callout-title">`,
						`<span class="docs-callout-icon" aria-hidden="true">${meta.icon}</span>`,
						`<span>${meta.label}</span>`,
						`</div>`,
						`<div class="docs-callout-body">${inner}</div>`,
						`</aside>\n`,
					].join('');
				}
				return `<blockquote>\n${this.parser.parse(tokens)}</blockquote>\n`;
			},
			table(token: Tokens.Table) {
				const headerCells = token.header
					.map((cell) => {
						const align = cell.align ? ` style="text-align:${cell.align}"` : '';
						return `<th${align}>${this.parser.parseInline(cell.tokens)}</th>`;
					})
					.join('');
				const rows = token.rows
					.map((row) => {
						const cells = row
							.map((cell) => {
								const align = cell.align
									? ` style="text-align:${cell.align}"`
									: '';
								return `<td${align}>${this.parser.parseInline(cell.tokens)}</td>`;
							})
							.join('');
						return `<tr>${cells}</tr>`;
					})
					.join('\n');
				return `<div class="docs-table-wrap"><table><thead><tr>${headerCells}</tr></thead><tbody>${rows}</tbody></table></div>\n`;
			},
			link({ href, title, tokens }: Tokens.Link) {
				const inner = this.parser.parseInline(tokens);
				const safeHref = href ?? '';
				const isExternal = /^https?:\/\//i.test(safeHref);
				const titleAttr = title ? ` title="${escapeHtml(title)}"` : '';
				const externalAttrs = isExternal
					? ' target="_blank" rel="noopener noreferrer"'
					: '';
				return `<a href="${escapeHtml(safeHref)}"${titleAttr}${externalAttrs}>${inner}</a>`;
			},
		},
	});

	const html = instance.parse(body) as string;
	return { html, headings };
}

function compareMeta(a: DocMeta, b: DocMeta): number {
	if (a.order !== b.order) return a.order - b.order;
	return a.title.localeCompare(b.title);
}

function buildGroupsForTab(docs: DocMeta[]): SidebarGroup[] {
	const buckets = new Map<string, { minOrder: number; items: SidebarItem[] }>();
	for (const doc of docs) {
		const existing = buckets.get(doc.group);
		const item: SidebarItem = {
			slug: doc.slug,
			href: doc.href,
			title: doc.title,
			navLabel: doc.navLabel,
			contentType: doc.contentType,
			order: doc.order,
		};
		if (existing) {
			existing.minOrder = Math.min(existing.minOrder, doc.order);
			existing.items.push(item);
		} else {
			buckets.set(doc.group, { minOrder: doc.order, items: [item] });
		}
	}

	return [...buckets.entries()]
		.sort((a, b) => {
			if (a[1].minOrder !== b[1].minOrder) return a[1].minOrder - b[1].minOrder;
			return a[0].localeCompare(b[0]);
		})
		.map(([label, bucket]) => ({
			label,
			items: bucket.items.sort((a, b) => {
				if (a.order !== b.order) return a.order - b.order;
				return a.navLabel.localeCompare(b.navLabel);
			}),
		}));
}

export function getAllDocs(): DocMeta[] {
	return [...readSources().values()]
		.map((entry) => entry.meta)
		.sort(compareMeta);
}

export function getNonIndexDocSlugs(): string[] {
	return getAllDocs()
		.filter((doc) => doc.slug !== '')
		.map((doc) => doc.slug);
}

export function getRawDocSlugs(): string[] {
	return getAllDocs().map((doc) =>
		doc.slug === '' ? 'index.txt' : `${doc.slug}.txt`,
	);
}

export function getRawMarkdownBySlug(slug: string): string | null {
	return readSources().get(slug)?.rawMarkdown ?? null;
}

export function getDocsNav(): TabNav[] {
	const sources = readSources();
	const nonIndexDocs = [...sources.values()]
		.map((s) => s.meta)
		.filter((doc) => doc.slug !== '');

	const hrefSet = new Set(nonIndexDocs.map((doc) => doc.href));

	return DOC_TABS.map((tab) => {
		const tabDocs = nonIndexDocs
			.filter((doc) => doc.tab === tab.id)
			.sort(compareMeta);
		const groups = buildGroupsForTab(tabDocs);
		const firstDoc = groups[0]?.items[0];
		const href = hrefSet.has(tab.basePath)
			? tab.basePath
			: (firstDoc?.href ?? '/docs/');

		return {
			id: tab.id,
			label: tab.label,
			href,
			description: tab.description,
			hasDocs: tabDocs.length > 0,
			groups,
		};
	});
}

export function getTabHref(tabId: DocTab): string {
	return getDocsNav().find((tab) => tab.id === tabId)?.href ?? '/docs/';
}

export function getPopularGuides(): PopularGuide[] {
	const sources = readSources();
	const selected: PopularGuide[] = [];
	const seen = new Set<string>();

	const pushDoc = (meta: DocMeta) => {
		if (seen.has(meta.slug) || meta.slug === '') return;
		seen.add(meta.slug);
		selected.push({
			title: meta.title,
			description: meta.description,
			href: meta.href,
			tabLabel: TAB_LABELS.get(meta.tab) ?? meta.tab,
			contentType: meta.contentType,
		});
	};

	for (const slug of POPULAR_DOC_SLUGS) {
		const match = sources.get(slug);
		if (match) pushDoc(match.meta);
	}

	if (selected.length < 6) {
		for (const doc of getAllDocs()) {
			if (selected.length >= 6) break;
			pushDoc(doc);
		}
	}

	return selected;
}

function neighborsForDoc(meta: DocMeta): {
	prev: DocLink | null;
	next: DocLink | null;
} {
	if (meta.slug === '') return { prev: null, next: null };
	const nav = getDocsNav().find((tab) => tab.id === meta.tab);
	if (!nav) return { prev: null, next: null };

	const flat = nav.groups.flatMap((group) =>
		group.items.map((item) => ({
			title: item.title,
			navLabel: item.navLabel,
			href: item.href,
			group: group.label,
		})),
	);
	const index = flat.findIndex((item) => item.href === meta.href);
	if (index === -1) return { prev: null, next: null };

	return {
		prev: index > 0 ? (flat.at(index - 1) ?? null) : null,
		next: index < flat.length - 1 ? (flat.at(index + 1) ?? null) : null,
	};
}

function breadcrumbsForDoc(meta: DocMeta): BreadcrumbItem[] {
	const items: BreadcrumbItem[] = [{ label: 'Docs', href: '/docs/' }];
	if (meta.slug === '') return items;
	const tabLabel = TAB_LABELS.get(meta.tab) ?? meta.tab;
	items.push({ label: tabLabel, href: getTabHref(meta.tab) });
	if (meta.group && meta.group !== tabLabel) {
		items.push({ label: meta.group, href: meta.href });
	}
	return items;
}

export async function getRenderedDoc(
	slug: string,
): Promise<RenderedDoc | null> {
	if (!renderedCache) renderedCache = new Map();
	const cached = renderedCache.get(slug);
	if (cached) return cached;

	const source = readSources().get(slug);
	if (!source) return null;

	const highlighter = await getHighlighter();
	const { html, headings } = renderMarkdown(source.body, highlighter);
	const { prev, next } = neighborsForDoc(source.meta);

	const rendered: RenderedDoc = {
		...source.meta,
		html,
		headings,
		rawBody: source.body,
		rawMarkdown: source.rawMarkdown,
		readingMinutes: estimateReadingMinutes(source.body),
		breadcrumbs: breadcrumbsForDoc(source.meta),
		prev,
		next,
	};
	renderedCache.set(slug, rendered);
	return rendered;
}

export async function getSearchIndex(): Promise<SearchEntry[]> {
	const docs = getAllDocs();
	const entries: SearchEntry[] = [];
	for (const meta of docs) {
		const rendered = await getRenderedDoc(meta.slug);
		if (!rendered) continue;
		const plain = toPlainText(rendered.rawBody);
		entries.push({
			slug: meta.slug,
			href: meta.href,
			title: meta.title,
			navLabel: meta.navLabel,
			tab: meta.tab,
			tabLabel:
				meta.slug === '' ? 'Docs' : (TAB_LABELS.get(meta.tab) ?? meta.tab),
			group: meta.group,
			contentType: meta.contentType,
			description: meta.description,
			headings: rendered.headings.map((heading) => heading.text),
			excerpt: plain.slice(0, 1400),
		});
	}
	return entries;
}
