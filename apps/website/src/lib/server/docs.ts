import { Marked, type Token, type Tokens } from 'marked';
import { createHighlighter, type Highlighter } from 'shiki';
import { parse as parseYaml } from 'yaml';
import {
	DOC_ROOT_LABELS,
	DOC_TABS,
	DOC_TABS_BY_LOCALE,
	POPULAR_DOC_SLUGS,
	docsBasePath,
	type BreadcrumbItem,
	type ContentType,
	type DocHeading,
	type DocLink,
	type DocLocale,
	type DocMeta,
	type DocTab,
	type PopularGuide,
	type RenderedDoc,
	type SearchEntry,
	type SidebarGroup,
	type SidebarItem,
	type TabNav,
} from '$lib/docs-types';
import { fillLinuxKey } from '$lib/server/linux-key';
import { siteConfig } from '$lib/site-config';

const RAW_DOCS_EN = import.meta.glob('/src/content/docs/**/*.md', {
	query: '?raw',
	import: 'default',
	eager: true,
}) as Record<string, string>;

const RAW_DOCS_FR = import.meta.glob('/src/content/docs-fr/**/*.md', {
	query: '?raw',
	import: 'default',
	eager: true,
}) as Record<string, string>;

const RAW_DOCS_ES = import.meta.glob('/src/content/docs-es/**/*.md', {
	query: '?raw',
	import: 'default',
	eager: true,
}) as Record<string, string>;

const RAW_DOCS_BY_LOCALE: Record<DocLocale, Record<string, string>> = {
	en: RAW_DOCS_EN,
	fr: RAW_DOCS_FR,
	es: RAW_DOCS_ES,
};

const VALID_TABS = new Set<DocTab>(DOC_TABS.map((t) => t.id));
const VALID_CONTENT_TYPES = new Set<ContentType>([
	'Landing',
	'Tutorial',
	'How-to',
	'Reference',
	'Conceptual',
	'Troubleshooting',
]);

const TAB_LABELS_BY_LOCALE: Record<DocLocale, Map<DocTab, string>> = {
	en: new Map<DocTab, string>(
		DOC_TABS_BY_LOCALE.en.map((tab) => [tab.id, tab.label]),
	),
	fr: new Map<DocTab, string>(
		DOC_TABS_BY_LOCALE.fr.map((tab) => [tab.id, tab.label]),
	),
	es: new Map<DocTab, string>(
		DOC_TABS_BY_LOCALE.es.map((tab) => [tab.id, tab.label]),
	),
};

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
		icon: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="m11.25 11.25.041-.02a.75.75 0 0 1 1.063.852l-.708 2.836a.75.75 0 0 0 1.063.853l.041-.021M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0Zm-9-3.75h.008v.008H12V8.25Z"/></svg>',
	},
	TIP: {
		className: 'docs-callout-tip',
		label: 'Tip',
		icon: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M12 18v-5.25m0 0a6.01 6.01 0 0 0 1.5-.189m-1.5.189a6.01 6.01 0 0 1-1.5-.189m3.75 7.478a12.06 12.06 0 0 1-4.5 0m3.75 2.383a14.406 14.406 0 0 1-3 0M14.25 18v-.192c0-.983.658-1.823 1.508-2.316a7.5 7.5 0 1 0-7.517 0c.85.493 1.509 1.333 1.509 2.316V18"/></svg>',
	},
	IMPORTANT: {
		className: 'docs-callout-important',
		label: 'Important',
		icon: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M12 9v3.75m9-.75a9 9 0 1 1-18 0 9 9 0 0 1 18 0Zm-9 3.75h.008v.008H12v-.008Z"/></svg>',
	},
	WARNING: {
		className: 'docs-callout-warning',
		label: 'Warning',
		icon: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M12 9v3.75m-9.303 3.376c-.866 1.5.217 3.374 1.948 3.374h14.71c1.73 0 2.813-1.874 1.948-3.374L13.949 3.378c-.866-1.5-3.032-1.5-3.898 0L2.697 16.126ZM12 15.75h.007v.008H12v-.008Z"/></svg>',
	},
	CAUTION: {
		className: 'docs-callout-caution',
		label: 'Caution',
		icon: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M12 9v3.75m0-10.036A11.959 11.959 0 0 1 3.598 6 11.99 11.99 0 0 0 3 9.75c0 5.592 3.824 10.29 9 11.622 5.176-1.332 9-6.03 9-11.622 0-1.31-.21-2.57-.598-3.75h-.152c-3.196 0-6.1-1.25-8.25-3.286Zm0 13.036h.008v.008H12v-.008Z"/></svg>',
	},
};

const COPY_ICON =
	'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="M15.75 17.25v3.375c0 .621-.504 1.125-1.125 1.125h-9.75a1.125 1.125 0 0 1-1.125-1.125V7.875c0-.621.504-1.125 1.125-1.125H6.75a9.06 9.06 0 0 1 1.5.124m7.5 10.376h3.375c.621 0 1.125-.504 1.125-1.125V11.25c0-4.46-3.243-8.161-7.5-8.876a9.06 9.06 0 0 0-1.5-.124H9.375c-.621 0-1.125.504-1.125 1.125v3.5m7.5 10.375H9.375a1.125 1.125 0 0 1-1.125-1.125v-9.25m12 6.625v-1.875a3.375 3.375 0 0 0-3.375-3.375h-1.5a1.125 1.125 0 0 1-1.125-1.125v-1.5a3.375 3.375 0 0 0-3.375-3.375H9.75"/></svg>';

const CHECK_ICON =
	'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="14" height="14" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true"><path stroke-linecap="round" stroke-linejoin="round" d="m4.5 12.75 6 6 9-13.5"/></svg>';

interface ParsedSource {
	meta: DocMeta;
	body: string;
	rawMarkdown: string;
}

const CALLOUT_LABELS_BY_LOCALE: Record<DocLocale, Record<string, string>> = {
	en: {
		NOTE: 'Note',
		TIP: 'Tip',
		IMPORTANT: 'Important',
		WARNING: 'Warning',
		CAUTION: 'Caution',
	},
	fr: {
		NOTE: 'Note',
		TIP: 'Astuce',
		IMPORTANT: 'Important',
		WARNING: 'Avertissement',
		CAUTION: 'Attention',
	},
	es: {
		NOTE: 'Nota',
		TIP: 'Consejo',
		IMPORTANT: 'Importante',
		WARNING: 'Advertencia',
		CAUTION: 'Precaución',
	},
};

const RENDER_STRINGS: Record<
	DocLocale,
	{
		linkToHeading: (text: string) => string;
		copyCodeAria: string;
		copyLabel: string;
		defaultDocTitle: string;
		defaultGroup: string;
	}
> = {
	en: {
		linkToHeading: (text) => `Link to ${text}`,
		copyCodeAria: 'Copy code',
		copyLabel: 'Copy',
		defaultDocTitle: 'Documentation',
		defaultGroup: 'Overview',
	},
	fr: {
		linkToHeading: (text) => `Lien vers ${text}`,
		copyCodeAria: 'Copier le code',
		copyLabel: 'Copier',
		defaultDocTitle: 'Documentation',
		defaultGroup: 'Aperçu',
	},
	es: {
		linkToHeading: (text) => `Enlace a ${text}`,
		copyCodeAria: 'Copiar código',
		copyLabel: 'Copiar',
		defaultDocTitle: 'Documentación',
		defaultGroup: 'Resumen',
	},
};

let highlighterPromise: Promise<Highlighter> | null = null;
const parsedSourcesCache: Record<
	DocLocale,
	Map<string, ParsedSource> | null
> = {
	en: null,
	fr: null,
	es: null,
};
const renderedCache: Record<DocLocale, Map<string, RenderedDoc> | null> = {
	en: null,
	fr: null,
	es: null,
};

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

function filePathToSlug(filePath: string, locale: DocLocale): string {
	const prefix =
		locale === 'fr'
			? /^\/src\/content\/docs-fr\//
			: locale === 'es'
				? /^\/src\/content\/docs-es\//
				: /^\/src\/content\/docs\//;
	const relative = filePath.replace(prefix, '').replace(/\.md$/, '');
	if (relative === 'index') return '';
	if (relative.endsWith('/index')) return relative.slice(0, -'/index'.length);
	return relative;
}

export function docHref(slug: string, locale: DocLocale = 'en'): string {
	const base = docsBasePath(locale);
	return slug === '' ? base : `${base}${slug}/`;
}

export function docRawHref(slug: string, locale: DocLocale = 'en'): string {
	const base = docsBasePath(locale);
	return slug === '' ? `${base}raw/index.txt` : `${base}raw/${slug}.txt`;
}

function titleFromSlug(slug: string, locale: DocLocale): string {
	if (!slug) return RENDER_STRINGS[locale].defaultDocTitle;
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

function readSources(locale: DocLocale = 'en'): Map<string, ParsedSource> {
	const cached = parsedSourcesCache[locale];
	if (cached) return cached;

	const sources = new Map<string, ParsedSource>();
	for (const [filePath, source] of Object.entries(RAW_DOCS_BY_LOCALE[locale])) {
		const rawMarkdown = fillLinuxKey(source);
		const slug = filePathToSlug(filePath, locale);
		const { data, body } = parseFrontmatter(rawMarkdown);
		const h1 = stripLeadingH1(body);
		const title =
			typeof data.title === 'string' && data.title.trim()
				? data.title.trim()
				: h1.extractedTitle || titleFromSlug(slug, locale);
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
				: RENDER_STRINGS[locale].defaultGroup;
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
				href: docHref(slug, locale),
				rawHref: docRawHref(slug, locale),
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

	parsedSourcesCache[locale] = sources;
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
	locale: DocLocale,
): { html: string; headings: DocHeading[] } {
	const headings: DocHeading[] = [];
	const usedIds = new Map<string, number>();
	const strings = RENDER_STRINGS[locale];
	const calloutLabels = CALLOUT_LABELS_BY_LOCALE[locale];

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
					return `<h${depth} id="${escapeHtml(id)}"><span>${inner}</span><a class="docs-heading-anchor" href="#${escapeHtml(id)}" aria-label="${escapeHtml(strings.linkToHeading(plain))}">#</a></h${depth}>\n`;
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
					`<button type="button" class="docs-copy-btn" data-copy-code aria-label="${escapeHtml(strings.copyCodeAria)}">`,
					`<span class="docs-copy-icon docs-copy-icon-default">${COPY_ICON}</span>`,
					`<span class="docs-copy-icon docs-copy-icon-done">${CHECK_ICON}</span>`,
					`<span class="docs-copy-label">${escapeHtml(strings.copyLabel)}</span>`,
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
					const label = calloutLabels[callout.type] ?? meta.label;
					const inner = this.parser.parse(callout.bodyTokens);
					return [
						`<aside class="docs-callout ${meta.className}" role="note">`,
						`<div class="docs-callout-title">`,
						`<span class="docs-callout-icon" aria-hidden="true">${meta.icon}</span>`,
						`<span>${label}</span>`,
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

export function getAllDocs(locale: DocLocale = 'en'): DocMeta[] {
	return [...readSources(locale).values()]
		.map((entry) => entry.meta)
		.sort(compareMeta);
}

export function getNonIndexDocSlugs(locale: DocLocale = 'en'): string[] {
	return getAllDocs(locale)
		.filter((doc) => doc.slug !== '')
		.map((doc) => doc.slug);
}

export function getRawDocSlugs(locale: DocLocale = 'en'): string[] {
	return getAllDocs(locale).map((doc) =>
		doc.slug === '' ? 'index.txt' : `${doc.slug}.txt`,
	);
}

export function getRawMarkdownBySlug(
	slug: string,
	locale: DocLocale = 'en',
): string | null {
	return readSources(locale).get(slug)?.rawMarkdown ?? null;
}

export function getDocsNav(locale: DocLocale = 'en'): TabNav[] {
	const sources = readSources(locale);
	const nonIndexDocs = [...sources.values()]
		.map((s) => s.meta)
		.filter((doc) => doc.slug !== '');

	const hrefSet = new Set(nonIndexDocs.map((doc) => doc.href));
	const base = docsBasePath(locale);

	return DOC_TABS_BY_LOCALE[locale].map((tab) => {
		const tabDocs = nonIndexDocs
			.filter((doc) => doc.tab === tab.id)
			.sort(compareMeta);
		const groups = buildGroupsForTab(tabDocs);
		const firstDoc = groups[0]?.items[0];
		const href = hrefSet.has(tab.basePath)
			? tab.basePath
			: (firstDoc?.href ?? base);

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

export function getTabHref(tabId: DocTab, locale: DocLocale = 'en'): string {
	return (
		getDocsNav(locale).find((tab) => tab.id === tabId)?.href ??
		docsBasePath(locale)
	);
}

export function getPopularGuides(locale: DocLocale = 'en'): PopularGuide[] {
	const sources = readSources(locale);
	const tabLabels = TAB_LABELS_BY_LOCALE[locale];
	const selected: PopularGuide[] = [];
	const seen = new Set<string>();

	const pushDoc = (meta: DocMeta) => {
		if (seen.has(meta.slug) || meta.slug === '') return;
		seen.add(meta.slug);
		selected.push({
			title: meta.title,
			description: meta.description,
			href: meta.href,
			tabLabel: tabLabels.get(meta.tab) ?? meta.tab,
			contentType: meta.contentType,
		});
	};

	for (const slug of POPULAR_DOC_SLUGS) {
		const match = sources.get(slug);
		if (match) pushDoc(match.meta);
	}

	if (selected.length < 6) {
		for (const doc of getAllDocs(locale)) {
			if (selected.length >= 6) break;
			pushDoc(doc);
		}
	}

	return selected;
}

function neighborsForDoc(
	meta: DocMeta,
	locale: DocLocale,
): {
	prev: DocLink | null;
	next: DocLink | null;
} {
	if (meta.slug === '') return { prev: null, next: null };
	const nav = getDocsNav(locale).find((tab) => tab.id === meta.tab);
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

function breadcrumbsForDoc(meta: DocMeta, locale: DocLocale): BreadcrumbItem[] {
	const items: BreadcrumbItem[] = [
		{ label: DOC_ROOT_LABELS[locale], href: docsBasePath(locale) },
	];
	if (meta.slug === '') return items;
	const tabLabel = TAB_LABELS_BY_LOCALE[locale].get(meta.tab) ?? meta.tab;
	items.push({ label: tabLabel, href: getTabHref(meta.tab, locale) });
	if (meta.group && meta.group !== tabLabel) {
		items.push({ label: meta.group, href: meta.href });
	}
	return items;
}

export async function getRenderedDoc(
	slug: string,
	locale: DocLocale = 'en',
): Promise<RenderedDoc | null> {
	let cache = renderedCache[locale];
	if (!cache) {
		cache = new Map();
		renderedCache[locale] = cache;
	}
	const cached = cache.get(slug);
	if (cached) return cached;

	const source = readSources(locale).get(slug);
	if (!source) return null;

	const highlighter = await getHighlighter();
	const { html, headings } = renderMarkdown(source.body, highlighter, locale);
	const { prev, next } = neighborsForDoc(source.meta, locale);

	const rendered: RenderedDoc = {
		...source.meta,
		html,
		headings,
		rawBody: source.body,
		rawMarkdown: source.rawMarkdown,
		readingMinutes: estimateReadingMinutes(source.body),
		breadcrumbs: breadcrumbsForDoc(source.meta, locale),
		prev,
		next,
	};
	cache.set(slug, rendered);
	return rendered;
}

export async function getSearchIndex(
	locale: DocLocale = 'en',
): Promise<SearchEntry[]> {
	const docs = getAllDocs(locale);
	const tabLabels = TAB_LABELS_BY_LOCALE[locale];
	const rootLabel = DOC_ROOT_LABELS[locale];
	const entries: SearchEntry[] = [];
	for (const meta of docs) {
		const rendered = await getRenderedDoc(meta.slug, locale);
		if (!rendered) continue;
		const plain = toPlainText(rendered.rawBody);
		entries.push({
			slug: meta.slug,
			href: meta.href,
			title: meta.title,
			navLabel: meta.navLabel,
			tab: meta.tab,
			tabLabel:
				meta.slug === '' ? rootLabel : (tabLabels.get(meta.tab) ?? meta.tab),
			group: meta.group,
			contentType: meta.contentType,
			description: meta.description,
			headings: rendered.headings.map((heading) => heading.text),
			excerpt: plain.slice(0, 1400),
		});
	}
	return entries;
}
