import { mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
	diagrams,
	type BadgeTone,
	type CodeLine,
	type DiagramBadge,
	type DiagramIcon,
	type DiagramSpec,
	type TreeCard,
	type TreeNode,
} from './diagrams';

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
const WEBSITE_DIR = resolve(SCRIPT_DIR, '../..');
const OUT_DIR = join(WEBSITE_DIR, 'static/blog/diagrams');

const FONT_LATIN_PATH = join(
	WEBSITE_DIR,
	'node_modules/@fontsource-variable/manrope/files/manrope-latin-wght-normal.woff2',
);
const FONT_LATIN_EXT_PATH = join(
	WEBSITE_DIR,
	'node_modules/@fontsource-variable/manrope/files/manrope-latin-ext-wght-normal.woff2',
);

const BRAVE_CANDIDATES = [
	process.env.CHROME_PATH,
	'/Applications/Brave Browser.app/Contents/MacOS/Brave Browser',
	'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
	'/Applications/Chromium.app/Contents/MacOS/Chromium',
].filter((p): p is string => Boolean(p));

function escapeHtml(text: string): string {
	return text
		.replaceAll('&', '&amp;')
		.replaceAll('<', '&lt;')
		.replaceAll('>', '&gt;')
		.replaceAll('"', '&quot;');
}

function iconSvg(icon: DiagramIcon, size = 24, stroke = 'currentColor'): string {
	const attrs = `width="${size}" height="${size}" viewBox="0 0 24 24" fill="none" stroke="${stroke}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"`;
	switch (icon) {
		case 'folder':
			return `<svg ${attrs}><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2Z"/></svg>`;
		case 'file-md':
			return `<svg ${attrs}><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6"/><path d="M8 15v-4l2 2 2-2v4"/><path d="M15 11v4m0 0-1.5-1.5M15 15l1.5-1.5"/></svg>`;
		case 'database':
			return `<svg ${attrs}><ellipse cx="12" cy="5" rx="8" ry="3"/><path d="M4 5v14c0 1.66 3.58 3 8 3s8-1.34 8-3V5"/><path d="M4 12c0 1.66 3.58 3 8 3s8-1.34 8-3"/></svg>`;
		case 'archive':
			return `<svg ${attrs}><rect x="3" y="4" width="18" height="4" rx="1"/><path d="M5 8v10a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8"/><path d="M10 12h4"/></svg>`;
		case 'lock':
			return `<svg ${attrs}><rect x="4" y="11" width="16" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/></svg>`;
		case 'cloud':
			return `<svg ${attrs}><path d="M17.5 19H7a4.5 4.5 0 0 1-.5-8.97A6 6 0 0 1 18.2 9a3.5 3.5 0 0 1-.7 10Z"/></svg>`;
		case 'calendar':
			return `<svg ${attrs}><rect x="3" y="5" width="18" height="16" rx="2"/><path d="M16 3v4M8 3v4M3 10h18"/></svg>`;
		case 'check-square':
			return `<svg ${attrs}><rect x="3" y="3" width="18" height="18" rx="4"/><path d="m8.5 12.2 2.3 2.3 4.7-5"/></svg>`;
		case 'mic':
			return `<svg ${attrs}><rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3"/></svg>`;
		case 'code':
			return `<svg ${attrs}><path d="m8 17-5-5 5-5M16 7l5 5-5 5M13.5 4l-3 16"/></svg>`;
		case 'terminal':
			return `<svg ${attrs}><path d="m5 8 4 4-4 4M11 16h8"/></svg>`;
		case 'shield':
			return `<svg ${attrs}><path d="M12 3 5 6v6c0 4.8 3.2 8.2 7 9 3.8-.8 7-4.2 7-9V6Z"/><path d="m9 12 2 2 4-4"/></svg>`;
		case 'alert':
			return `<svg ${attrs}><path d="M12 3 2.5 20h19Z"/><path d="M12 10v4M12 17h.01"/></svg>`;
		case 'git':
			return `<svg ${attrs}><circle cx="6" cy="6" r="2.5"/><circle cx="18" cy="6" r="2.5"/><circle cx="6" cy="18" r="2.5"/><path d="M6 8.5v7M8.5 6H12a3 3 0 0 1 3 3v1a3 3 0 0 1-3 3H6"/></svg>`;
		case 'layers':
			return `<svg ${attrs}><path d="m12 3 9 5-9 5-9-5Z"/><path d="m3 12 9 5 9-5"/><path d="m3 16 9 5 9-5"/></svg>`;
		case 'arrow-right':
			return `<svg ${attrs}><path d="M5 12h14m-5-5 5 5-5 5"/></svg>`;
		case 'globe':
			return `<svg ${attrs}><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/></svg>`;
		case 'cpu':
			return `<svg ${attrs}><rect x="6" y="6" width="12" height="12" rx="2"/><path d="M9 2v4M15 2v4M9 18v4M15 18v4M2 9h4M2 15h4M18 9h4M18 15h4"/></svg>`;
		case 'hard-drive':
			return `<svg ${attrs}><rect x="3" y="13" width="18" height="7" rx="2"/><path d="M5 13l2-7h10l2 7M7 16.5h.01M11 16.5h6"/></svg>`;
		case 'box':
			return `<svg ${attrs}><path d="M12 3 4 7.5v9L12 21l8-4.5v-9Z"/><path d="M12 12l8-4.5M12 12v9M12 12 4 7.5"/></svg>`;
		case 'file-code':
			return `<svg ${attrs}><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8Z"/><path d="M14 2v6h6M10 13l-2 2 2 2M14 13l2 2-2 2"/></svg>`;
		case 'settings':
			return `<svg ${attrs}><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.93 4.93l2.12 2.12M16.95 16.95l2.12 2.12M2 12h3M19 12h3M4.93 19.07l2.12-2.12M16.95 7.05l2.12-2.12"/></svg>`;
		case 'download':
			return `<svg ${attrs}><path d="M12 3v12m0 0-4-4m4 4 4-4M4 17v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/></svg>`;
	}
}

/**
 * Tactile DeepSeek-Harness-style colored file badge icon (e.g. MD, DB, BAK, UUID, DIR).
 */
function fileTypeBadge(node: TreeNode): string {
	const name = node.name.toLowerCase();
	if (node.icon === 'database' || name.endsWith('.db') || name.endsWith('.sqlite')) {
		return `<span class="ftype ftype-db" aria-hidden="true">DB</span>`;
	}
	if (node.icon === 'archive' || name.includes('backup')) {
		return `<span class="ftype ftype-bak" aria-hidden="true">BAK</span>`;
	}
	if (name.includes('...') && name.endsWith('.md')) {
		return `<span class="ftype ftype-uuid" aria-hidden="true">ID</span>`;
	}
	if (node.icon === 'file-md' || name.endsWith('.md')) {
		return `<span class="ftype ftype-md" aria-hidden="true">MD</span>`;
	}
	return `<span class="ftype ftype-dir" aria-hidden="true">${iconSvg(node.icon, 24, '#4f4cc4')}</span>`;
}

function renderBadge(badge?: DiagramBadge): string {
	if (!badge) return '';
	return `<span class="pill pill-${badge.tone}">${escapeHtml(badge.label)}</span>`;
}

function renderHeader(eyebrow: string | undefined, title: string): string {
	return `
		<header class="diag-header">
			${eyebrow ? `<div class="eyebrow">${escapeHtml(eyebrow)}</div>` : ''}
			<h1 class="diag-title">${escapeHtml(title)}</h1>
		</header>
	`;
}

function renderCodeLines(lines: ReadonlyArray<CodeLine>, lineNumbers = false): string {
	return lines
		.map((line, i) => {
			const content =
				line.tokens.length === 0
					? '&nbsp;'
					: line.tokens
							.map((t) => {
								const cls = t.kind && t.kind !== 'plain' ? `tok-${t.kind}` : '';
								return cls
									? `<span class="${cls}">${escapeHtml(t.text)}</span>`
									: escapeHtml(t.text);
							})
							.join('');
			return `<div class="code-line">${lineNumbers ? `<span class="line-no">${i + 1}</span>` : ''}<span class="line-src">${content}</span></div>`;
		})
		.join('\n');
}

type DiagramLang = 'en' | 'fr' | 'es';

const NODE_SUBTITLES: Record<
	DiagramLang,
	{
		opaque: string;
		roadmap: string;
		daily: string;
		task: string;
		plainMd: string;
		indexSqlite: string;
		singleDb: string;
		backups: string;
		syncMeta: string;
		folder: string;
	}
> = {
	en: {
		opaque: 'Opaque ID filename in sync target',
		roadmap: 'Plain Markdown project note',
		daily: 'Daily journal note',
		task: 'Plain Markdown task record',
		plainMd: 'Plain Markdown document',
		indexSqlite: 'Outside folder · rebuildable',
		singleDb: 'All notes stored in one file',
		backups: 'Scheduled database backups',
		syncMeta: 'Internal sync metadata',
		folder: 'Folder',
	},
	fr: {
		opaque: 'Note Markdown au nom opaque',
		roadmap: 'Note de projet en Markdown brut',
		daily: 'Note de journal quotidien',
		task: 'Fiche de tâche en Markdown',
		plainMd: 'Document Markdown brut',
		indexSqlite: 'Hors du dossier · reconstructible',
		singleDb: 'Toutes les notes dans un seul fichier',
		backups: 'Instantanés planifiés de la base',
		syncMeta: 'Métadonnées internes de synchro',
		folder: 'Dossier',
	},
	es: {
		opaque: 'Nota Markdown con nombre opaco',
		roadmap: 'Nota de proyecto en Markdown plano',
		daily: 'Nota de diario cotidiano',
		task: 'Ficha de tarea en Markdown',
		plainMd: 'Documento Markdown plano',
		indexSqlite: 'Fuera de la carpeta · reconstruible',
		singleDb: 'Todas las notas en un solo archivo',
		backups: 'Copias programadas de la base',
		syncMeta: 'Metadatos internos de sincronización',
		folder: 'Carpeta',
	},
};

function renderNodeSubtitle(node: TreeNode, fallbackLang: DiagramLang): string {
	const name = node.name.toLowerCase();
	const t = NODE_SUBTITLES[fallbackLang];
	if (name.endsWith('.md')) {
		if (name.includes('...')) return t.opaque;
		if (
			name.includes('roadmap') ||
			name.includes('feuille-de-route') ||
			name.includes('hoja-de-ruta')
		) {
			return t.roadmap;
		}
		if (name.includes('2026-')) return t.daily;
		if (
			name.includes('review-api') ||
			name.includes('relire-pr') ||
			name.includes('revisar-pr')
		) {
			return t.task;
		}
		return t.plainMd;
	}
	if (name === 'index.sqlite') return t.indexSqlite;
	if (name.endsWith('.db') || name.endsWith('.sqlite')) return t.singleDb;
	if (name.includes('backup')) return t.backups;
	if (name === 'locks/' || name === '.resource/') return t.syncMeta;
	return t.folder;
}

function renderTreeCard(card: TreeCard, lang: DiagramLang): string {
	// Tactile DeepSeek-Harness-style elevated file cards!
	const rows = card.nodes
		.map((node) => {
			const indent = node.depth ? node.depth * 30 : 0;
			const isFile =
				node.icon === 'file-md' ||
				node.icon === 'database' ||
				node.icon === 'archive' ||
				!node.name.endsWith('/');
			const sub = renderNodeSubtitle(node, lang);

			if (isFile) {
				return `
					<div class="tfile-row" style="margin-left:${indent}px">
						${indent > 0 ? `<span class="branch-l" aria-hidden="true"></span>` : ''}
						<div class="tfile-card ${node.highlight ? 'tfile-highlight' : ''} ${node.muted ? 'tfile-muted' : ''}">
							${fileTypeBadge(node)}
							<div class="tfile-meta">
								<div class="tfile-top">
									<span class="tfile-name">${escapeHtml(node.name)}</span>
									${renderBadge(node.badge)}
								</div>
								<span class="tfile-sub">${escapeHtml(sub)}</span>
							</div>
						</div>
					</div>
				`;
			}

			return `
				<div class="tdir-row ${node.muted ? 'tdir-muted' : ''}" style="margin-left:${indent}px">
					${indent > 0 ? `<span class="branch-l-sm" aria-hidden="true"></span>` : ''}
					<span class="tdir-icon">${iconSvg(node.icon, 20, node.muted ? '#8b8a92' : '#6663d8')}</span>
					<span class="tdir-name">${escapeHtml(node.name)}</span>
					${renderBadge(node.badge)}
				</div>
			`;
		})
		.join('\n');

	const snippet = card.codeSnippet
		? `
			<div class="float-code">
				<div class="float-code-head">
					<span class="dot dot-r"></span><span class="dot dot-y"></span><span class="dot dot-g"></span>
					<span class="float-code-label">${escapeHtml(card.codeSnippet.label)}</span>
				</div>
				<div class="float-code-body">
					${card.codeSnippet.lines
						.map(
							(l) =>
								`<div class="fc-line fc-${l.tone ?? 'normal'}">${escapeHtml(l.text)}</div>`,
						)
						.join('')}
				</div>
			</div>
		`
		: '';

	const footer = card.footerPoints?.length
		? `
			<div class="panel-footer">
				${card.footerPoints
					.map(
						(p) => `
							<div class="fp-row fp-${p.tone ?? 'neutral'}">
								<span class="fp-dot">${p.tone === 'positive' ? '✓' : p.tone === 'warning' ? '!' : '·'}</span>
								<span>${escapeHtml(p.text)}</span>
							</div>
						`,
					)
					.join('')}
			</div>
		`
		: '';

	return `
		<section class="panel ${card.accent ? 'panel-accent' : ''}">
			<div class="panel-head">
				<div class="panel-head-left">
					${card.icon ? `<span class="icon-tile ${card.accent ? 'icon-tile-brand' : 'icon-tile-neutral'}">${iconSvg(card.icon, 24, card.accent ? '#6663d8' : '#4a4950')}</span>` : ''}
					<div>
						<h2 class="panel-title">${escapeHtml(card.title)}</h2>
						${card.subtitle ? `<p class="panel-sub">${escapeHtml(card.subtitle)}</p>` : ''}
					</div>
				</div>
			</div>
			<div class="tfile-stack">${rows}</div>
			${snippet}
			${footer}
		</section>
	`;
}

function renderTrees(spec: Extract<DiagramSpec, { kind: 'trees' }>): string {
	return `
		<div class="grid-2">
			${renderTreeCard(spec.left, spec.lang)}
			${renderTreeCard(spec.right, spec.lang)}
		</div>
	`;
}

function renderThreeCol(spec: Extract<DiagramSpec, { kind: 'three-col' }>): string {
	const cols = spec.columns
		.map(
			(col) => `
				<section class="panel ${col.accent ? 'panel-accent' : ''}">
					<div class="panel-head col-head">
						<div>
							<h2 class="panel-title">${escapeHtml(col.title)}</h2>
							<p class="panel-sub">${escapeHtml(col.subtitle)}</p>
						</div>
						${renderBadge(col.badge)}
					</div>
					<div class="mini-card-list">
						${col.points
							.map(
								(p) => `
									<div class="mini-row mini-${p.tone}">
										<span class="mini-mark">${p.tone === 'positive' ? '✓' : '−'}</span>
										<span>${escapeHtml(p.text)}</span>
									</div>
								`,
							)
							.join('')}
					</div>
				</section>
			`,
		)
		.join('\n');
	return `<div class="grid-3">${cols}</div>`;
}

function renderKvVsPoints(spec: Extract<DiagramSpec, { kind: 'kv-vs-points' }>): string {
	const leftRows = spec.left.rows
		.map(
			(r) => `
				<div class="kv-card">
					<span class="kv-label">${escapeHtml(r.label)}</span>
					<span class="kv-val ${r.mono ? 'mono' : ''}">${escapeHtml(r.value)}</span>
				</div>
			`,
		)
		.join('\n');

	const rightNodes = spec.right.nodes
		.map((n) => {
			const isFile = n.icon === 'database' || n.icon === 'file-md';
			const indent = n.depth ? n.depth * 26 : 0;
			return `
				<div class="tfile-card tfile-compact ${n.muted ? 'tfile-muted' : ''}" style="margin-left:${indent}px">
					${isFile ? fileTypeBadge(n) : `<span class="ftype ftype-dir">${iconSvg(n.icon, 22, '#4f4cc4')}</span>`}
					<div class="tfile-meta">
						<div class="tfile-top">
							<span class="tfile-name">${escapeHtml(n.name)}</span>
							${renderBadge(n.badge)}
						</div>
					</div>
				</div>
			`;
		})
		.join('\n');

	const rightPoints = spec.right.points
		.map(
			(pt) => `
				<div class="fp-row fp-positive">
					<span class="fp-dot">✓</span>
					<span>${escapeHtml(pt)}</span>
				</div>
			`,
		)
		.join('\n');

	return `
		<div class="grid-2">
			<section class="panel">
				<div class="panel-head">
					<div class="panel-head-left">
						<span class="icon-tile icon-tile-neutral">${iconSvg(spec.left.icon, 24, '#525158')}</span>
						<h2 class="panel-title">${escapeHtml(spec.left.title)}</h2>
					</div>
					${renderBadge(spec.left.badge)}
				</div>
				<div class="kv-stack">${leftRows}</div>
			</section>
			<section class="panel panel-accent">
				<div class="panel-head">
					<div class="panel-head-left">
						<span class="icon-tile icon-tile-brand">${iconSvg(spec.right.icon, 24, '#6663d8')}</span>
						<h2 class="panel-title">${escapeHtml(spec.right.title)}</h2>
					</div>
					${renderBadge(spec.right.badge)}
				</div>
				<div class="tfile-stack">${rightNodes}</div>
				<div class="panel-footer">${rightPoints}</div>
			</section>
		</div>
	`;
}

function renderFlowLane(lane: Extract<DiagramSpec, { kind: 'flow-compare' }>['top']): string {
	const items: string[] = [];
	lane.nodes.forEach((n, idx) => {
		const toneColor =
			n.icon === 'database'
				? lane.accent
					? '#6663d8'
					: '#525158'
				: n.icon === 'folder'
					? '#4f4cc4'
					: '#211d1d';
		items.push(`
			<div class="flow-node ${lane.accent ? 'flow-node-accent' : ''}">
				<span class="icon-tile ${lane.accent ? 'icon-tile-brand' : 'icon-tile-neutral'}">${iconSvg(n.icon, 24, toneColor)}</span>
				<div class="flow-node-text">
					<div class="flow-node-label ${n.mono ? 'mono' : ''}">${escapeHtml(n.label)}</div>
					<div class="flow-node-sub">${escapeHtml(n.sub)}</div>
				</div>
			</div>
		`);
		const conn = lane.connectors[idx];
		if (conn) {
			const arrow = conn.style === 'two-way' ? '⇄' : conn.style === 'one-way' ? '→' : '⇢';
			items.push(`
				<div class="flow-conn flow-conn-${conn.style} ${lane.accent ? 'flow-conn-accent' : ''}">
					<span class="flow-conn-pill">${escapeHtml(conn.label)}</span>
					<span class="flow-arrow">${arrow}</span>
				</div>
			`);
		}
	});

	const notes = lane.notes
		.map(
			(nt) => `
				<div class="lane-note lane-note-${nt.tone}">
					<span class="fp-dot">${nt.tone === 'positive' ? '✓' : '!'}</span>
					<span>${escapeHtml(nt.text)}</span>
				</div>
			`,
		)
		.join('');

	return `
		<section class="panel lane-panel ${lane.accent ? 'panel-accent' : ''}">
			<div class="panel-head lane-head">
				<h2 class="panel-title">${escapeHtml(lane.title)}</h2>
				${renderBadge(lane.badge)}
			</div>
			<div class="flow-row">${items.join('')}</div>
			<div class="lane-notes">${notes}</div>
		</section>
	`;
}

function renderFlowCompare(spec: Extract<DiagramSpec, { kind: 'flow-compare' }>): string {
	return `
		<div class="lane-stack">
			${renderFlowLane(spec.top)}
			${renderFlowLane(spec.bottom)}
		</div>
	`;
}

function renderSilosVsHub(spec: Extract<DiagramSpec, { kind: 'silos-vs-hub' }>): string {
	const leftItems = spec.left.items
		.map(
			(item) => `
				<div class="icon-card">
					<span class="icon-tile icon-tile-neutral">${iconSvg(item.icon, 24, '#211d1d')}</span>
					<div class="icon-card-meta">
						<div class="icon-card-top">
							<span class="icon-card-title">${escapeHtml(item.label)}</span>
							${renderBadge(item.badge)}
						</div>
						<span class="icon-card-sub">${escapeHtml(item.detail)}</span>
					</div>
				</div>
			`,
		)
		.join('\n');

	const chips = spec.right.chips
		.map(
			(c) => `
				<div class="hub-tile">
					<span class="hub-tile-icon">${iconSvg(c.icon, 22, '#6663d8')}</span>
					<span class="hub-tile-label">${escapeHtml(c.label)}</span>
				</div>
			`,
		)
		.join('\n');

	const points = spec.right.points
		.map(
			(p) => `
				<div class="fp-row fp-positive">
					<span class="fp-dot">✓</span>
					<span>${escapeHtml(p)}</span>
				</div>
			`,
		)
		.join('\n');

	return `
		<div class="grid-2 grid-silo">
			<section class="panel">
				<div class="panel-head">
					<div>
						<h2 class="panel-title">${escapeHtml(spec.left.title)}</h2>
						${spec.left.subtitle ? `<p class="panel-sub">${escapeHtml(spec.left.subtitle)}</p>` : ''}
					</div>
				</div>
				<div class="icon-card-stack">${leftItems}</div>
			</section>
			<section class="panel panel-accent">
				<div class="panel-head">
					<div>
						<h2 class="panel-title">${escapeHtml(spec.right.title)}</h2>
						${spec.right.subtitle ? `<p class="panel-sub">${escapeHtml(spec.right.subtitle)}</p>` : ''}
					</div>
					${renderBadge(spec.right.badge)}
				</div>
				<div class="hub-grid">${chips}</div>
				<div class="panel-footer">${points}</div>
			</section>
		</div>
	`;
}

function renderCodeAndList(spec: Extract<DiagramSpec, { kind: 'code-and-list' }>): string {
	const fontSize = spec.code.fontSize ?? 20;
	const steps = spec.right.steps
		.map(
			(s) => `
				<div class="icon-card icon-card-step">
					<span class="icon-tile icon-tile-brand">${iconSvg(s.icon ?? 'terminal', 22, '#6663d8')}</span>
					<div class="icon-card-meta">
						<div class="icon-card-top">
							<span class="step-tag">${escapeHtml(s.label)}</span>
							<span class="icon-card-title">${escapeHtml(s.title)}</span>
						</div>
						${s.detail ? `<span class="icon-card-sub">${escapeHtml(s.detail)}</span>` : ''}
						${s.monoChip ? `<span class="mono-chip">${escapeHtml(s.monoChip)}</span>` : ''}
					</div>
				</div>
			`,
		)
		.join('\n');

	const ext = spec.code.filename.split('.').pop()?.toUpperCase() ?? 'TXT';
	const badgeClass =
		spec.code.mode === 'terminal'
			? 'ftype-sh'
			: ext === 'TOML'
				? 'ftype-toml'
				: ext === 'JSON'
					? 'ftype-json'
					: 'ftype-md';
	const badgeText = spec.code.mode === 'terminal' ? 'SH' : ext === 'TOML' ? 'TOML' : ext === 'JSON' ? 'JSON' : 'MD';

	return `
		<div class="grid-custom" style="grid-template-columns: ${spec.leftRatio ?? '1.1fr 1fr'}">
			<section class="code-win ${spec.code.mode === 'terminal' ? 'code-win-term' : ''}">
				<div class="code-win-head">
					<div class="code-win-left">
						<span class="dot dot-r"></span><span class="dot dot-y"></span><span class="dot dot-g"></span>
						<span class="ftype ftype-sm ${badgeClass}">${escapeHtml(badgeText)}</span>
						<span class="code-win-name">${escapeHtml(spec.code.filename)}</span>
					</div>
				</div>
				<div class="code-win-body" style="font-size:${fontSize}px">
					${renderCodeLines(spec.code.lines, spec.code.lineNumbers)}
				</div>
			</section>
			<section class="panel ${spec.right.accent ? 'panel-accent' : ''}">
				<div class="panel-head">
					<h2 class="panel-title">${escapeHtml(spec.right.title)}</h2>
					${renderBadge(spec.right.badge)}
				</div>
				<div class="icon-card-stack">${steps}</div>
			</section>
		</div>
	`;
}

function renderStacks(spec: Extract<DiagramSpec, { kind: 'stacks' }>): string {
	const renderSide = (side: Extract<DiagramSpec, { kind: 'stacks' }>['left'] & { accent?: boolean; note?: string }) => {
		const layers = side.layers
			.map((l, idx) => {
				const arrow =
					idx < side.layers.length - 1
						? `<div class="stack-arrow" aria-hidden="true">↓</div>`
						: '';
				const chips = l.chips
					? `<div class="chip-wrap">${l.chips.map((c) => `<span class="tiny-chip">${escapeHtml(c)}</span>`).join('')}</div>`
					: '';
				return `
					<div class="stack-layer stack-${l.tone ?? 'default'}">
						<div class="stack-top">
							<span class="stack-title">${escapeHtml(l.title)}</span>
							${renderBadge(l.badge)}
						</div>
						${l.subtitle ? `<p class="stack-sub">${escapeHtml(l.subtitle)}</p>` : ''}
						${chips}
					</div>
					${arrow}
				`;
			})
			.join('\n');

		return `
			<section class="panel ${side.accent ? 'panel-accent' : ''}">
				<div class="panel-head">
					<h2 class="panel-title">${escapeHtml(side.title)}</h2>
					${renderBadge(side.badge)}
				</div>
				<div class="stack-col">${layers}</div>
				${side.note ? `<div class="panel-footer"><div class="fp-row fp-positive"><span class="fp-dot">✓</span><span>${escapeHtml(side.note)}</span></div></div>` : ''}
			</section>
		`;
	};

	return `<div class="grid-2">${renderSide(spec.left)}${renderSide(spec.right)}</div>`;
}

function renderTimelineAndGuard(spec: Extract<DiagramSpec, { kind: 'timeline-and-guard' }>): string {
	const steps = spec.left.steps
		.map(
			(s, idx) => `
				<div class="tl-row">
					<div class="tl-rail">
						<span class="tl-num tl-${s.tone ?? 'default'}">${escapeHtml(s.number)}</span>
						${idx < spec.left.steps.length - 1 ? `<span class="tl-line"></span>` : ''}
					</div>
					<div class="tl-card tl-card-${s.tone ?? 'default'}">
						<div class="tl-top">
							<span class="tl-title">${escapeHtml(s.title)}</span>
							${renderBadge(s.badge)}
						</div>
						${s.detail ? `<span class="tl-detail">${escapeHtml(s.detail)}</span>` : ''}
						${s.codeChip ? `<span class="mono-chip">${escapeHtml(s.codeChip)}</span>` : ''}
					</div>
				</div>
			`,
		)
		.join('\n');

	const callout = spec.left.callout
		? `
			<div class="tl-callout tl-callout-${spec.left.callout.tone}">
				<span class="tl-callout-label">${escapeHtml(spec.left.callout.label)}</span>
				<span class="tl-callout-text">${escapeHtml(spec.left.callout.text)}</span>
			</div>
		`
		: '';

	const points = spec.right.points
		.map(
			(p) => `
				<div class="icon-card icon-card-lg">
					<span class="icon-tile icon-tile-brand">${iconSvg(p.icon, 24, '#6663d8')}</span>
					<div class="icon-card-meta">
						<span class="icon-card-title">${escapeHtml(p.title)}</span>
						<span class="icon-card-sub">${escapeHtml(p.detail)}</span>
					</div>
				</div>
			`,
		)
		.join('\n');

	return `
		<div class="grid-custom" style="grid-template-columns: 1.15fr 1fr">
			<section class="panel">
				<div class="panel-head">
					<h2 class="panel-title">${escapeHtml(spec.left.title)}</h2>
					${renderBadge(spec.left.badge)}
				</div>
				<div class="tl-stack">${steps}</div>
				${callout}
			</section>
			<section class="panel ${spec.right.accent ? 'panel-accent' : ''}">
				<div class="panel-head">
					<h2 class="panel-title">${escapeHtml(spec.right.title)}</h2>
					${renderBadge(spec.right.badge)}
				</div>
				<div class="icon-card-stack icon-card-stack-spacious">${points}</div>
			</section>
		</div>
	`;
}

function renderBarChart(spec: Extract<DiagramSpec, { kind: 'bar-chart' }>): string {
	const bars = spec.bars
		.map((b) => {
			const pct = b.value === 0 ? 0.8 : Math.max(2.6, (b.value / spec.maxValue) * 100);
			return `
				<div class="bar-row ${b.tone !== 'muted' ? 'bar-row-noura' : ''}">
					<div class="bar-meta">
						<span class="bar-label">${escapeHtml(b.label)}</span>
						<span class="bar-sub">${escapeHtml(b.sublabel)}</span>
					</div>
					<div class="bar-track">
						<div class="bar-fill bar-${b.tone}" style="width:${pct.toFixed(2)}%"></div>
					</div>
					<span class="bar-val bar-val-${b.tone}">${escapeHtml(b.valueLabel)}</span>
				</div>
			`;
		})
		.join('\n');

	const footerItems = spec.footerItems
		.map(
			(f) => `
				<div class="price-pill ${f.accent ? 'price-pill-accent' : ''}">
					<span class="price-pill-label">${escapeHtml(f.label)}</span>
					<span class="price-pill-val">${escapeHtml(f.value)}</span>
				</div>
			`,
		)
		.join('\n');

	return `
		<section class="panel bar-panel">
			<div class="bar-list">${bars}</div>
			<div class="bar-footer">
				<span class="bar-footer-title">${escapeHtml(spec.footerTitle)}</span>
				<div class="price-pills">${footerItems}</div>
			</div>
		</section>
	`;
}

function renderCodeVsUi(spec: Extract<DiagramSpec, { kind: 'code-vs-ui' }>): string {
	const leftLines = spec.left.lines
		.map((l) => `<div class="code-line"><span class="line-src">${escapeHtml(l)}</span></div>`)
		.join('\n');
	const queryLines = spec.left.queryLines
		.map(
			(l) =>
				`<div class="code-line"><span class="line-src ${l.startsWith('```') ? 'tok-section' : 'tok-key'}">${escapeHtml(l)}</span></div>`,
		)
		.join('\n');

	const chips = spec.right.filterChips
		.map((c, idx) => `<span class="ui-chip ${idx === 0 ? 'ui-chip-active' : ''}">${escapeHtml(c)}</span>`)
		.join('');

	const tasks = spec.right.tasks
		.map(
			(t) => `
				<div class="task-card">
					<span class="task-check" aria-hidden="true"></span>
					<div class="task-meta">
						<span class="task-title">${escapeHtml(t.title)}</span>
						<div class="task-pills">
							<span class="tpill tpill-date">${iconSvg('calendar', 14, '#636161')} ${escapeHtml(t.due)}</span>
							<span class="tpill tpill-${t.priorityTone}">${escapeHtml(t.priority)}</span>
							${t.repeat ? `<span class="tpill tpill-repeat">${escapeHtml(t.repeat)}</span>` : ''}
						</div>
					</div>
				</div>
			`,
		)
		.join('\n');

	const points = spec.right.points
		.map((p) => `<div class="fp-row fp-positive"><span class="fp-dot">✓</span><span>${escapeHtml(p)}</span></div>`)
		.join('');

	return `
		<div class="grid-2">
			<section class="panel">
				<div class="panel-head">
					<h2 class="panel-title">${escapeHtml(spec.left.title)}</h2>
				</div>
				<div class="code-win">
					<div class="code-win-head">
						<div class="code-win-left">
							<span class="dot dot-r"></span><span class="dot dot-y"></span><span class="dot dot-g"></span>
							<span class="ftype ftype-sm ftype-md">MD</span>
							<span class="code-win-name">${escapeHtml(spec.left.filename)}</span>
						</div>
					</div>
					<div class="code-win-body" style="font-size:19px">
						${leftLines}
						<div class="code-spacer"></div>
						${queryLines}
					</div>
				</div>
			</section>
			<section class="panel panel-accent">
				<div class="panel-head">
					<h2 class="panel-title">${escapeHtml(spec.right.title)}</h2>
					${renderBadge(spec.right.badge)}
				</div>
				<div class="ui-toolbar">
					<div class="ui-chips">${chips}</div>
					<span class="ui-toolbar-label">${escapeHtml(spec.right.toolbarLabel)}</span>
				</div>
				<div class="task-stack">${tasks}</div>
				<div class="panel-footer">${points}</div>
			</section>
		</div>
	`;
}

function renderStepsVsBenefits(spec: Extract<DiagramSpec, { kind: 'steps-vs-benefits' }>): string {
	const steps = spec.left.steps
		.map(
			(s, idx) => `
				<div class="tl-row">
					<div class="tl-rail">
						<span class="tl-num tl-warning">${escapeHtml(s.number)}</span>
						${idx < spec.left.steps.length - 1 ? `<span class="tl-line"></span>` : ''}
					</div>
					<div class="tl-card">
						<span class="tl-title">${escapeHtml(s.title)}</span>
						<span class="tl-detail">${escapeHtml(s.detail)}</span>
					</div>
				</div>
			`,
		)
		.join('\n');

	const items = spec.right.items
		.map(
			(it) => `
				<div class="icon-card icon-card-lg">
					<span class="icon-tile icon-tile-brand">${iconSvg(it.icon, 24, '#6663d8')}</span>
					<div class="icon-card-meta">
						<span class="icon-card-title">${escapeHtml(it.title)}</span>
						<span class="icon-card-sub">${escapeHtml(it.detail)}</span>
					</div>
				</div>
			`,
		)
		.join('\n');

	return `
		<div class="grid-2">
			<section class="panel">
				<div class="panel-head">
					<h2 class="panel-title">${escapeHtml(spec.left.title)}</h2>
					${renderBadge(spec.left.badge)}
				</div>
				<div class="tl-stack">${steps}</div>
			</section>
			<section class="panel ${spec.right.accent ? 'panel-accent' : ''}">
				<div class="panel-head">
					<h2 class="panel-title">${escapeHtml(spec.right.title)}</h2>
					${renderBadge(spec.right.badge)}
				</div>
				<div class="icon-card-stack icon-card-stack-spacious">${items}</div>
			</section>
		</div>
	`;
}

function renderBody(spec: DiagramSpec): string {
	switch (spec.kind) {
		case 'trees':
			return renderTrees(spec);
		case 'three-col':
			return renderThreeCol(spec);
		case 'kv-vs-points':
			return renderKvVsPoints(spec);
		case 'flow-compare':
			return renderFlowCompare(spec);
		case 'silos-vs-hub':
			return renderSilosVsHub(spec);
		case 'code-and-list':
			return renderCodeAndList(spec);
		case 'stacks':
			return renderStacks(spec);
		case 'timeline-and-guard':
			return renderTimelineAndGuard(spec);
		case 'bar-chart':
			return renderBarChart(spec);
		case 'code-vs-ui':
			return renderCodeVsUi(spec);
		case 'steps-vs-benefits':
			return renderStepsVsBenefits(spec);
	}
}

function renderHtml(spec: DiagramSpec, fontLatinB64: string, fontLatinExtB64: string): string {
	const fontFaces = `
		@font-face {
			font-family: 'Manrope Variable';
			font-style: normal;
			font-weight: 200 800;
			font-display: block;
			src: url('data:font/woff2;base64,${fontLatinExtB64}') format('woff2');
			unicode-range: U+0100-02BA, U+02BD-02C5, U+02C7-02CC, U+02CE-02D7, U+02DD-02FF, U+0304, U+0308, U+0329, U+1D00-1DBF, U+1E00-1E9F, U+1EF2-1EFF, U+2020, U+20A0-20AB, U+20AD-20C0, U+2113, U+2C60-2C7F, U+A720-A7FF;
		}
		@font-face {
			font-family: 'Manrope Variable';
			font-style: normal;
			font-weight: 200 800;
			font-display: block;
			src: url('data:font/woff2;base64,${fontLatinB64}') format('woff2');
			unicode-range: U+0000-00FF, U+0131, U+0152-0153, U+02BB-02BC, U+02C6, U+02DA, U+02DC, U+0304, U+0308, U+0329, U+2000-206F, U+20AC, U+2122, U+2191, U+2193, U+2212, U+2215, U+FEFF, U+FFFD;
		}
	`;

	return `<!doctype html>
<html lang="${spec.lang}">
<head>
<meta charset="utf-8" />
<style>
	${fontFaces}
	* { box-sizing: border-box; margin: 0; padding: 0; }
	html, body {
		width: ${spec.width}px;
		height: ${spec.height}px;
		overflow: hidden;
		font-family: 'Manrope Variable', -apple-system, BlinkMacSystemFont, sans-serif;
		color: #211d1d;
		-webkit-font-smoothing: antialiased;
	}
	.mono {
		font-family: ui-monospace, 'SF Mono', SFMono-Regular, Menlo, Monaco, Consolas, monospace;
	}
	.canvas {
		position: relative;
		width: ${spec.width}px;
		height: ${spec.height}px;
		padding: 46px 56px 50px;
		display: flex;
		flex-direction: column;
		gap: 28px;
		background:
			radial-gradient(60% 70% at 15% 12%, #ffffff 0%, rgba(255,255,255,0) 70%),
			radial-gradient(55% 65% at 88% 88%, #e5e5ff 0%, rgba(229,229,255,0) 72%),
			linear-gradient(155deg, #f9f8ff 0%, #f4f2ff 50%, #efedff 100%);
	}
	.canvas-border {
		position: absolute;
		inset: 0;
		box-shadow: inset 0 0 0 1px rgba(233,232,239,0.75);
		pointer-events: none;
	}

	/* Header */
	.diag-header {
		display: flex;
		flex-direction: column;
		gap: 8px;
		flex-shrink: 0;
	}
	.eyebrow {
		font-size: 18px;
		font-weight: 700;
		letter-spacing: 0.04em;
		text-transform: uppercase;
		color: #6663d8;
	}
	.diag-title {
		font-size: 40px;
		font-weight: 680;
		letter-spacing: -0.04em;
		line-height: 1.1;
		color: #0f0f10;
	}

	/* Grids */
	.grid-2 {
		flex: 1;
		min-height: 0;
		display: grid;
		grid-template-columns: 1fr 1fr;
		gap: 26px;
	}
	.grid-3 {
		flex: 1;
		min-height: 0;
		display: grid;
		grid-template-columns: 1fr 1fr 1fr;
		gap: 22px;
	}
	.grid-custom {
		flex: 1;
		min-height: 0;
		display: grid;
		gap: 26px;
	}

	/* Outer editorial panels */
	.panel {
		min-width: 0;
		min-height: 0;
		display: flex;
		flex-direction: column;
		gap: 20px;
		padding: 28px;
		border-radius: 28px;
		background: rgba(255, 255, 255, 0.88);
		border: 1px solid #e9e8ef;
		box-shadow:
			0 18px 42px rgba(44, 42, 58, 0.055),
			0 3px 10px rgba(44, 42, 58, 0.025),
			inset 0 1px 0 #ffffff;
	}
	.panel-accent {
		background: #ffffff;
		border-color: rgba(102, 99, 216, 0.28);
		box-shadow:
			0 22px 48px rgba(102, 99, 216, 0.09),
			0 4px 12px rgba(44, 42, 58, 0.03),
			inset 0 1px 0 #ffffff;
	}
	.panel-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 14px;
		flex-shrink: 0;
	}
	.col-head {
		flex-direction: column;
		align-items: flex-start;
		gap: 12px;
	}
	.panel-head-left {
		display: flex;
		align-items: center;
		gap: 14px;
		min-width: 0;
	}
	.panel-title {
		font-size: 25px;
		font-weight: 680;
		letter-spacing: -0.025em;
		line-height: 1.2;
		color: #0f0f10;
	}
	.panel-sub {
		margin-top: 3px;
		font-size: 18px;
		font-weight: 500;
		color: #636161;
	}

	/* Pills & badges */
	.pill {
		display: inline-flex;
		align-items: center;
		padding: 5px 12px;
		border-radius: 999px;
		font-size: 15px;
		font-weight: 660;
		letter-spacing: -0.01em;
		white-space: nowrap;
		flex-shrink: 0;
	}
	.pill-neutral { background: #f4f4f7; color: #525158; border: 1px solid #e7e6ec; }
	.pill-brand { background: #f1efff; color: #4f4cc4; border: 1px solid rgba(102, 99, 216, 0.2); }
	.pill-positive { background: #f4f4f7; color: #211d1d; border: 1px solid #dcdbe4; }
	.pill-warning { background: #f4f4f7; color: #525158; border: 1px solid #e2e1ea; }
	.pill-danger { background: #ecebf1; color: #0f0f10; border: 1px solid #d5d3df; }

	/* Soft square icon tiles (DeepSeek Harness craft!) */
	.icon-tile {
		width: 48px;
		height: 48px;
		border-radius: 14px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		border: 1px solid #e9e8ef;
		box-shadow: 0 3px 8px rgba(44, 42, 58, 0.04), inset 0 1px 0 #ffffff;
	}
	.icon-tile-neutral { background: #f4f4f7; }
	.icon-tile-brand { background: #f1efff; border-color: rgba(102, 99, 216, 0.18); }
	.icon-tile-pos { background: #f4f4f7; border-color: #e2e1ea; }
	.icon-tile-danger { background: #efedf4; border-color: #d8d6e2; }

	/* Colored file-type badges (MD, DB, BAK, ID, JSON, TOML, SH) */
	.ftype {
		width: 48px;
		height: 48px;
		border-radius: 13px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
		font-size: 14px;
		font-weight: 800;
		letter-spacing: 0.02em;
		color: #ffffff;
		box-shadow: 0 6px 14px rgba(44, 42, 58, 0.12), inset 0 1px 0 rgba(255,255,255,0.28);
	}
	.ftype-sm {
		width: 30px;
		height: 24px;
		border-radius: 7px;
		font-size: 10px;
		box-shadow: none;
	}
	.ftype-md { background: #6663d8; }
	.ftype-db { background: #525158; }
	.ftype-bak { background: #74727e; }
	.ftype-uuid { background: #211d1d; }
	.ftype-json { background: #4f4cc4; }
	.ftype-toml { background: #3f3d47; }
	.ftype-sh { background: #16161a; }
	.ftype-dir {
		background: #f1efff;
		border: 1px solid rgba(102, 99, 216, 0.22);
		color: #4f4cc4;
		box-shadow: none;
	}

	/* Tactile file-tree cards */
	.tfile-stack {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.tdir-row {
		position: relative;
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 6px 8px;
	}
	.tdir-muted { opacity: 0.72; }
	.tdir-icon { display: inline-flex; align-items: center; }
	.tdir-name {
		font-family: ui-monospace, 'SF Mono', SFMono-Regular, Menlo, monospace;
		font-size: 20px;
		font-weight: 600;
		color: #211d1d;
	}
	.tfile-row {
		position: relative;
		display: flex;
		align-items: center;
	}
	.branch-l {
		position: absolute;
		left: -18px;
		top: -12px;
		width: 16px;
		height: 46px;
		border-left: 2px solid #e2e0ec;
		border-bottom: 2px solid #e2e0ec;
		border-bottom-left-radius: 10px;
	}
	.branch-l-sm {
		position: absolute;
		left: -18px;
		top: -10px;
		width: 14px;
		height: 30px;
		border-left: 2px solid #e2e0ec;
		border-bottom: 2px solid #e2e0ec;
		border-bottom-left-radius: 8px;
	}
	.tfile-card {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 16px;
		padding: 15px 18px;
		border-radius: 18px;
		background: #ffffff;
		border: 1px solid #e9e8ef;
		box-shadow:
			0 10px 24px rgba(44, 42, 58, 0.055),
			0 2px 5px rgba(44, 42, 58, 0.025),
			inset 0 1px 0 #ffffff;
	}
	.tfile-compact {
		padding: 12px 16px;
	}
	.tfile-highlight {
		border-color: rgba(102, 99, 216, 0.34);
		background: linear-gradient(180deg, #ffffff 0%, #fbfaff 100%);
	}
	.tfile-muted {
		background: #fafafe;
		box-shadow: none;
		border-style: dashed;
	}
	.tfile-meta {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 3px;
	}
	.tfile-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.tfile-name {
		font-family: ui-monospace, 'SF Mono', SFMono-Regular, Menlo, monospace;
		font-size: 20px;
		font-weight: 650;
		color: #0f0f10;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.tfile-sub {
		font-size: 16px;
		font-weight: 500;
		color: #636161;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}

	/* Floating inline snippet inside Joplin tree card */
	.float-code {
		margin-top: auto;
		border-radius: 18px;
		overflow: hidden;
		background: #fafafe;
		border: 1px solid #e2e0ec;
		box-shadow: 0 14px 30px rgba(44, 42, 58, 0.07);
	}
	.float-code-head {
		display: flex;
		align-items: center;
		gap: 7px;
		padding: 10px 16px;
		background: #f2f1f8;
		border-bottom: 1px solid #e5e4ee;
	}
	.float-code-label {
		margin-left: 6px;
		font-family: ui-monospace, 'SF Mono', Menlo, monospace;
		font-size: 15px;
		font-weight: 600;
		color: #525158;
	}
	.float-code-body {
		padding: 14px 18px;
		font-family: ui-monospace, 'SF Mono', Menlo, monospace;
		font-size: 17px;
		line-height: 1.6;
	}
	.fc-normal { color: #0f0f10; font-weight: 600; }
	.fc-muted { color: #636161; }
	.fc-warn { color: #0f0f10; font-weight: 700; }

	/* Panel footer bullets */
	.panel-footer {
		margin-top: auto;
		padding-top: 18px;
		border-top: 1px solid #eeedf4;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.fp-row {
		display: flex;
		align-items: flex-start;
		gap: 11px;
		font-size: 18px;
		line-height: 1.45;
		font-weight: 500;
		color: #3a383c;
	}
	.fp-dot {
		width: 24px;
		height: 24px;
		border-radius: 999px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		font-size: 13px;
		font-weight: 800;
		flex-shrink: 0;
		margin-top: 1px;
	}
	.fp-positive .fp-dot { background: #f1efff; color: #5d5ad6; }
	.fp-warning .fp-dot { background: #ecebf1; color: #211d1d; }
	.fp-neutral .fp-dot { background: #f2f2f6; color: #636161; }

	/* Three-col comparison */
	.mini-card-list {
		display: flex;
		flex-direction: column;
		gap: 12px;
		flex: 1;
	}
	.mini-row {
		display: flex;
		align-items: flex-start;
		gap: 12px;
		padding: 15px 16px;
		border-radius: 16px;
		border: 1px solid #ecebf1;
		background: #fafafe;
		font-size: 19px;
		line-height: 1.42;
		font-weight: 520;
		color: #211d1d;
	}
	.mini-positive { background: #f7f6ff; border-color: rgba(102, 99, 216, 0.16); }
	.mini-negative { background: #fcfcfd; }
	.mini-mark {
		width: 26px;
		height: 26px;
		border-radius: 999px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		font-size: 15px;
		font-weight: 800;
		flex-shrink: 0;
		margin-top: 1px;
	}
	.mini-positive .mini-mark { background: #e5e5ff; color: #4f4cc4; }
	.mini-negative .mini-mark { background: #f1f0f5; color: #8c8a94; }

	/* KV cards */
	.kv-stack {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.kv-card {
		display: flex;
		flex-direction: column;
		gap: 4px;
		padding: 14px 18px;
		border-radius: 16px;
		background: #ffffff;
		border: 1px solid #e9e8ef;
		box-shadow: 0 6px 16px rgba(44, 42, 58, 0.04);
	}
	.kv-label {
		font-size: 14px;
		font-weight: 700;
		letter-spacing: 0.04em;
		text-transform: uppercase;
		color: #636161;
	}
	.kv-val {
		font-size: 19px;
		font-weight: 560;
		color: #0f0f10;
	}
	.kv-val.mono {
		font-size: 17.5px;
		color: #4f4cc4;
	}

	/* Flow compare lanes */
	.lane-stack {
		flex: 1;
		display: flex;
		flex-direction: column;
		gap: 24px;
	}
	.lane-panel {
		flex: 1;
		gap: 18px;
		padding: 26px 30px;
	}
	.lane-head { padding-bottom: 4px; }
	.flow-row {
		display: flex;
		align-items: center;
		gap: 14px;
	}
	.flow-node {
		flex: 1;
		min-width: 0;
		display: flex;
		align-items: center;
		gap: 14px;
		padding: 18px 20px;
		border-radius: 18px;
		background: #fafafe;
		border: 1px solid #e8e7ef;
		box-shadow: 0 8px 20px rgba(44, 42, 58, 0.04);
	}
	.flow-node-accent {
		background: #ffffff;
		border-color: rgba(102, 99, 216, 0.24);
	}
	.flow-node-text { min-width: 0; }
	.flow-node-label {
		font-size: 20px;
		font-weight: 680;
		color: #0f0f10;
		white-space: nowrap;
		overflow: hidden;
		text-overflow: ellipsis;
	}
	.flow-node-label.mono { font-size: 19px; }
	.flow-node-sub {
		margin-top: 3px;
		font-size: 16px;
		color: #636161;
		font-weight: 500;
	}
	.flow-conn {
		display: flex;
		flex-direction: column;
		align-items: center;
		gap: 2px;
		flex-shrink: 0;
		min-width: 112px;
	}
	.flow-conn-pill {
		font-size: 13px;
		font-weight: 700;
		color: #636161;
		white-space: nowrap;
	}
	.flow-conn-two-way .flow-conn-pill { color: #4f4cc4; }
	.flow-arrow {
		font-size: 26px;
		line-height: 1;
		color: #6663d8;
		font-weight: 700;
	}
	.flow-conn-dashed .flow-arrow { color: #636161; }
	.flow-conn-accent .flow-arrow { color: #6663d8; }
	.flow-conn-accent .flow-conn-pill { color: #4f4cc4; }
	.lane-notes {
		display: flex;
		gap: 16px;
		margin-top: auto;
	}
	.lane-note {
		flex: 1;
		display: flex;
		align-items: center;
		gap: 10px;
		padding: 12px 16px;
		border-radius: 14px;
		font-size: 17px;
		font-weight: 520;
	}
	.lane-note-warning { background: #f4f4f7; color: #211d1d; border: 1px solid #e2e1ea; }
	.lane-note-warning .fp-dot { background: #e8e7ef; color: #211d1d; }
	.lane-note-positive { background: #f4f2ff; color: #3f3ca8; border: 1px solid rgba(102, 99, 216, 0.2); }
	.lane-note-positive .fp-dot { background: #e5e5ff; color: #4f4cc4; }

	/* Icon cards (DeepSeek Harness Plugins panel style!) */
	.icon-card-stack {
		display: flex;
		flex-direction: column;
		gap: 12px;
	}
	.icon-card-stack-spacious {
		gap: 16px;
		flex: 1;
		justify-content: center;
	}
	.icon-card {
		display: flex;
		align-items: center;
		gap: 16px;
		padding: 14px 18px;
		border-radius: 18px;
		background: #ffffff;
		border: 1px solid #e9e8ef;
		box-shadow:
			0 8px 20px rgba(44, 42, 58, 0.045),
			0 2px 4px rgba(44, 42, 58, 0.02),
			inset 0 1px 0 #ffffff;
	}
	.icon-card-lg {
		padding: 20px 22px;
		align-items: flex-start;
	}
	.icon-card-step {
		align-items: flex-start;
	}
	.icon-card-meta {
		flex: 1;
		min-width: 0;
		display: flex;
		flex-direction: column;
		gap: 4px;
	}
	.icon-card-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		flex-wrap: nowrap;
	}
	.icon-card-step .icon-card-top {
		justify-content: flex-start;
		gap: 10px;
	}
	.icon-card-title {
		font-size: 20px;
		font-weight: 660;
		color: #0f0f10;
		line-height: 1.25;
	}
	.icon-card-sub {
		font-size: 16.5px;
		line-height: 1.42;
		color: #636161;
		font-weight: 500;
	}
	.step-tag {
		padding: 3px 9px;
		border-radius: 7px;
		background: #f1efff;
		color: #4f4cc4;
		font-size: 13px;
		font-weight: 700;
		white-space: nowrap;
		flex-shrink: 0;
	}
	.mono-chip {
		align-self: flex-start;
		margin-top: 3px;
		padding: 5px 11px;
		border-radius: 8px;
		background: #f4f2ff;
		border: 1px solid rgba(102, 99, 216, 0.16);
		font-family: ui-monospace, 'SF Mono', Menlo, monospace;
		font-size: 15.5px;
		font-weight: 600;
		color: #4f4cc4;
		white-space: nowrap;
	}

	/* Hub tile grid */
	.hub-grid {
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		gap: 14px;
		margin-top: 4px;
	}
	.hub-tile {
		display: flex;
		flex-direction: column;
		align-items: center;
		justify-content: center;
		gap: 10px;
		padding: 22px 14px;
		border-radius: 18px;
		background: linear-gradient(180deg, #faf9ff 0%, #f3f1ff 100%);
		border: 1px solid rgba(102, 99, 216, 0.18);
		box-shadow: 0 8px 20px rgba(102, 99, 216, 0.06);
	}
	.hub-tile-icon {
		width: 44px;
		height: 44px;
		border-radius: 13px;
		background: #ffffff;
		border: 1px solid rgba(102, 99, 216, 0.16);
		display: inline-flex;
		align-items: center;
		justify-content: center;
	}
	.hub-tile-label {
		font-family: ui-monospace, 'SF Mono', Menlo, monospace;
		font-size: 17px;
		font-weight: 650;
		color: #0f0f10;
		white-space: nowrap;
	}

	/* Code & terminal windows */
	.code-win {
		min-width: 0;
		display: flex;
		flex-direction: column;
		border-radius: 24px;
		overflow: hidden;
		background: #ffffff;
		border: 1px solid #e4e3ec;
		box-shadow:
			0 20px 44px rgba(44, 42, 58, 0.07),
			0 3px 10px rgba(44, 42, 58, 0.03);
	}
	.code-win-head {
		display: flex;
		align-items: center;
		justify-content: space-between;
		padding: 15px 20px;
		background: #f6f5fb;
		border-bottom: 1px solid #e9e8ef;
	}
	.code-win-left {
		display: flex;
		align-items: center;
		gap: 9px;
	}
	.dot {
		width: 11px;
		height: 11px;
		border-radius: 999px;
	}
	.dot-r { background: #e8e7ef; }
	.dot-y { background: #e8e7ef; }
	.dot-g { background: #e8e7ef; }
	.code-win-name {
		font-family: ui-monospace, 'SF Mono', Menlo, monospace;
		font-size: 16.5px;
		font-weight: 650;
		color: #3a383c;
	}
	.code-win-body {
		flex: 1;
		padding: 22px 24px;
		font-family: ui-monospace, 'SF Mono', SFMono-Regular, Menlo, Monaco, Consolas, monospace;
		line-height: 1.58;
		display: flex;
		flex-direction: column;
		justify-content: center;
		white-space: pre;
	}
	.code-line {
		display: flex;
		align-items: baseline;
		min-height: 1.48em;
	}
	.line-no {
		width: 34px;
		flex-shrink: 0;
		color: #b4b2be;
		user-select: none;
		text-align: right;
		margin-right: 18px;
		font-size: 0.88em;
	}
	.line-src { color: #211d1d; }
	.code-spacer { height: 14px; }
	.tok-key { color: #4f4cc4; font-weight: 600; }
	.tok-string { color: #211d1d; }
	.tok-section { color: #6663d8; font-weight: 700; }
	.tok-flag { color: #636161; }
	.tok-cmd { color: #0f0f10; font-weight: 700; }
	.tok-comment { color: #8c8a96; font-style: italic; }
	.tok-meta { color: #9c9aa8; }
	.tok-punct { color: #7a7885; }
	.tok-num { color: #0f0f10; font-weight: 600; }

	/* Dark-ink accent terminal kept light-editorial for Noura consistency */
	.code-win-term .code-win-body {
		background: #fafafe;
	}

	/* Architecture stacks */
	.stack-col {
		display: flex;
		flex-direction: column;
		gap: 8px;
		flex: 1;
		justify-content: center;
	}
	.stack-layer {
		padding: 18px 22px;
		border-radius: 18px;
		border: 1px solid #e9e8ef;
		background: #fafafe;
		display: flex;
		flex-direction: column;
		gap: 6px;
		box-shadow: 0 6px 16px rgba(44, 42, 58, 0.035);
	}
	.stack-brand {
		background: linear-gradient(180deg, #ffffff 0%, #f4f2ff 100%);
		border-color: rgba(102, 99, 216, 0.28);
	}
	.stack-warn {
		background: #f4f4f7;
		border-color: #dcdbe4;
	}
	.stack-muted {
		background: #f5f5f8;
	}
	.stack-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.stack-title {
		font-family: ui-monospace, 'SF Mono', Menlo, monospace;
		font-size: 20px;
		font-weight: 700;
		color: #0f0f10;
	}
	.stack-sub {
		font-size: 16.5px;
		color: #636161;
		font-weight: 500;
	}
	.chip-wrap {
		display: flex;
		flex-wrap: wrap;
		gap: 7px;
		margin-top: 2px;
	}
	.tiny-chip {
		padding: 3px 10px;
		border-radius: 7px;
		background: #ffffff;
		border: 1px solid #e2e0ec;
		font-family: ui-monospace, 'SF Mono', Menlo, monospace;
		font-size: 14.5px;
		font-weight: 600;
		color: #4a4950;
	}
	.stack-arrow {
		text-align: center;
		font-size: 22px;
		line-height: 1;
		color: #9e9cb0;
		font-weight: 700;
	}

	/* Timeline & sequences */
	.tl-stack {
		display: flex;
		flex-direction: column;
		gap: 12px;
		flex: 1;
		justify-content: center;
	}
	.tl-row {
		display: flex;
		gap: 16px;
		align-items: stretch;
	}
	.tl-rail {
		display: flex;
		flex-direction: column;
		align-items: center;
		width: 36px;
		flex-shrink: 0;
	}
	.tl-num {
		width: 36px;
		height: 36px;
		border-radius: 999px;
		display: inline-flex;
		align-items: center;
		justify-content: center;
		font-size: 17px;
		font-weight: 750;
		flex-shrink: 0;
		background: #f1f0f6;
		color: #3a383c;
		border: 1px solid #e4e2ec;
	}
	.tl-warning { background: #f4f4f7; color: #211d1d; border-color: #dcdbe4; }
	.tl-danger { background: #211d1d; color: #ffffff; border-color: #211d1d; }
	.tl-brand { background: #6663d8; color: #ffffff; border-color: #6663d8; }
	.tl-line {
		flex: 1;
		width: 2px;
		background: #e6e4ef;
		margin-top: 6px;
		margin-bottom: -6px;
	}
	.tl-card {
		flex: 1;
		min-width: 0;
		padding: 15px 18px;
		border-radius: 17px;
		background: #ffffff;
		border: 1px solid #e9e8ef;
		display: flex;
		flex-direction: column;
		gap: 5px;
		box-shadow: 0 7px 18px rgba(44, 42, 58, 0.04);
	}
	.tl-card-brand {
		background: #f7f6ff;
		border-color: rgba(102, 99, 216, 0.3);
	}
	.tl-card-danger {
		background: #f7f7fa;
		border-color: #d5d3df;
	}
	.tl-card-warning {
		background: #fafafc;
		border-color: #e2e1ea;
	}
	.tl-top {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 12px;
	}
	.tl-title {
		font-size: 20px;
		font-weight: 660;
		color: #0f0f10;
	}
	.tl-detail {
		font-size: 16.5px;
		color: #636161;
		line-height: 1.4;
		font-weight: 500;
	}
	.tl-callout {
		margin-top: auto;
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 14px;
		padding: 14px 18px;
		border-radius: 15px;
		background: #f4f4f7;
		border: 1px solid #d5d3df;
	}
	.tl-callout-label {
		font-size: 14px;
		font-weight: 750;
		text-transform: uppercase;
		letter-spacing: 0.04em;
		color: #0f0f10;
		white-space: nowrap;
	}
	.tl-callout-text {
		font-family: ui-monospace, 'SF Mono', Menlo, monospace;
		font-size: 16px;
		font-weight: 650;
		color: #211d1d;
	}

	/* Bar chart */
	.bar-panel {
		flex: 1;
		min-height: 0;
		gap: 16px;
		padding: 24px 30px;
	}
	.bar-list {
		display: flex;
		flex-direction: column;
		gap: 8px;
		flex: 1;
		min-height: 0;
		justify-content: center;
	}
	.bar-row {
		display: grid;
		grid-template-columns: 330px 1fr 145px;
		align-items: center;
		gap: 22px;
		padding: 6px 14px;
		border-radius: 13px;
	}
	.bar-row-noura {
		background: #f6f5ff;
		border: 1px solid rgba(102, 99, 216, 0.18);
	}
	.bar-meta {
		display: flex;
		flex-direction: column;
		gap: 1px;
		min-width: 0;
	}
	.bar-label {
		font-size: 19px;
		font-weight: 680;
		color: #0f0f10;
	}
	.bar-sub {
		font-size: 14.5px;
		color: #636161;
		font-weight: 500;
	}
	.bar-track {
		height: 20px;
		border-radius: 999px;
		background: #f1f0f6;
		overflow: hidden;
	}
	.bar-fill {
		height: 100%;
		border-radius: 999px;
	}
	.bar-muted { background: #c9c7d6; }
	.bar-brand { background: linear-gradient(90deg, #6663d8 0%, #8f8cff 100%); }
	.bar-free { background: #16161a; }
	.bar-val {
		text-align: right;
		font-family: ui-monospace, 'SF Mono', Menlo, monospace;
		font-size: 20px;
		font-weight: 700;
		color: #211d1d;
		white-space: nowrap;
	}
	.bar-val-brand { color: #4f4cc4; }
	.bar-val-free { color: #0f0f10; }
	.bar-footer {
		flex-shrink: 0;
		padding-top: 14px;
		border-top: 1px solid #eeedf4;
		display: flex;
		flex-direction: column;
		gap: 10px;
	}
	.bar-footer-title {
		font-size: 14px;
		font-weight: 700;
		letter-spacing: 0.03em;
		text-transform: uppercase;
		color: #636161;
	}
	.price-pills {
		display: grid;
		grid-template-columns: repeat(3, 1fr);
		gap: 14px;
	}
	.price-pill {
		padding: 11px 16px;
		border-radius: 14px;
		background: #fafafe;
		border: 1px solid #e9e8ef;
		display: flex;
		flex-direction: column;
		gap: 2px;
	}
	.price-pill-accent {
		background: #f4f2ff;
		border-color: rgba(102, 99, 216, 0.25);
	}
	.price-pill-label {
		font-size: 14.5px;
		font-weight: 600;
		color: #636161;
	}
	.price-pill-val {
		font-size: 17px;
		font-weight: 700;
		color: #0f0f10;
	}

	/* Native Tasks UI preview card */
	.ui-toolbar {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 10px;
		flex-shrink: 0;
	}
	.ui-chips {
		display: flex;
		gap: 8px;
	}
	.ui-chip {
		padding: 5px 12px;
		border-radius: 999px;
		font-size: 14.5px;
		font-weight: 640;
		color: #636161;
		background: #f4f4f7;
		border: 1px solid #e8e7ef;
	}
	.ui-chip-active {
		background: #f1efff;
		color: #4f4cc4;
		border-color: rgba(102, 99, 216, 0.24);
	}
	.ui-toolbar-label {
		font-size: 14.5px;
		color: #636161;
		font-weight: 560;
		white-space: nowrap;
	}
	.task-stack {
		display: flex;
		flex-direction: column;
		gap: 11px;
	}
	.task-card {
		display: flex;
		align-items: flex-start;
		gap: 14px;
		padding: 15px 18px;
		border-radius: 17px;
		background: #ffffff;
		border: 1px solid #e7e6f0;
		box-shadow: 0 10px 24px rgba(102, 99, 216, 0.06);
	}
	.task-check {
		width: 23px;
		height: 23px;
		border-radius: 7px;
		border: 2px solid #c5c4d6;
		flex-shrink: 0;
		margin-top: 2px;
	}
	.task-meta {
		display: flex;
		flex-direction: column;
		gap: 8px;
		min-width: 0;
	}
	.task-title {
		font-size: 20px;
		font-weight: 660;
		color: #0f0f10;
	}
	.task-pills {
		display: flex;
		flex-wrap: wrap;
		gap: 8px;
	}
	.tpill {
		display: inline-flex;
		align-items: center;
		gap: 5px;
		padding: 4px 11px;
		border-radius: 999px;
		font-size: 14.5px;
		font-weight: 650;
	}
	.tpill-date { background: #f4f4f7; color: #3a383c; }
	.tpill-high { background: #211d1d; color: #ffffff; }
	.tpill-medium { background: #ecebf1; color: #525158; }
	.tpill-repeat { background: #f1efff; color: #4f4cc4; }
</style>
</head>
<body>
	<div class="canvas">
		${renderHeader(spec.eyebrow, spec.title)}
		${renderBody(spec)}
		<div class="canvas-border"></div>
	</div>
</body>
</html>`;
}

async function runCommand(cmd: string[]): Promise<void> {
	const proc = Bun.spawn(cmd, { stdout: 'pipe', stderr: 'pipe' });
	const [exitCode, stderr] = await Promise.all([
		proc.exited,
		new Response(proc.stderr).text(),
	]);
	if (exitCode !== 0) {
		throw new Error(`Command failed (${exitCode}): ${cmd.join(' ')}\n${stderr.trim()}`);
	}
}

async function main(): Promise<void> {
	const filter = process.argv[2];
	const selected = filter
		? diagrams.filter((d) => d.id.includes(filter))
		: diagrams;

	if (selected.length === 0) {
		throw new Error(`No diagrams matched filter: ${filter}`);
	}

	let browserPath: string | undefined;
	for (const candidate of BRAVE_CANDIDATES) {
		if (await Bun.file(candidate).exists()) {
			browserPath = candidate;
			break;
		}
	}
	if (!browserPath) {
		throw new Error('Could not find Brave, Chrome, or Chromium executable.');
	}

	const [fontLatinBuf, fontLatinExtBuf] = await Promise.all([
		readFile(FONT_LATIN_PATH),
		readFile(FONT_LATIN_EXT_PATH),
	]);
	const fontLatinB64 = fontLatinBuf.toString('base64');
	const fontLatinExtB64 = fontLatinExtBuf.toString('base64');

	await mkdir(OUT_DIR, { recursive: true });
	const workDir = await mkdtemp(join(tmpdir(), 'noura-blog-diagrams-'));

	try {
		for (const spec of selected) {
			const htmlPath = join(workDir, `${spec.id}.html`);
			const pngPath = join(workDir, `${spec.id}.png`);
			const webpPath = join(OUT_DIR, `${spec.id}.webp`);

			const html = renderHtml(spec, fontLatinB64, fontLatinExtB64);
			await writeFile(htmlPath, html, 'utf8');

			await runCommand([
				browserPath,
				'--headless=new',
				'--disable-gpu',
				'--no-first-run',
				'--no-default-browser-check',
				'--hide-scrollbars',
				'--force-device-scale-factor=1',
				`--window-size=${spec.width},${spec.height}`,
				'--virtual-time-budget=1500',
				`--screenshot=${pngPath}`,
				`file://${htmlPath}`,
			]);

			await runCommand([
				'cwebp',
				'-quiet',
				'-q',
				'90',
				'-m',
				'6',
				pngPath,
				'-o',
				webpPath,
			]);

			console.log(`Generated ${spec.id}.webp (${spec.width}x${spec.height})`);
		}
	} finally {
		await rm(workDir, { recursive: true, force: true });
	}
}

main().catch((error) => {
	console.error(error);
	process.exit(1);
});
