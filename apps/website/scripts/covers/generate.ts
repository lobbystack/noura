import { mkdtemp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { SCENE_CSS, renderScene, type SceneId } from './scenes';

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));
const WEBSITE_DIR = resolve(SCRIPT_DIR, '../..');
const LOGOS_DIR = join(SCRIPT_DIR, 'logos');
const OUT_DIR = join(WEBSITE_DIR, 'static/blog');
const MANIFEST_PATH = join(SCRIPT_DIR, 'manifest.json');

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

type LogoId =
	| 'noura'
	| 'obsidian'
	| 'notion'
	| 'joplin'
	| 'logseq'
	| 'trilium'
	| 'clickup'
	| 'craft'
	| 'evernote'
	| 'onenote'
	| 'apple-notes'
	| 'anytype'
	| 'capacities'
	| 'bear'
	| 'typora'
	| 'affine'
	| 'appflowy'
	| 'upnote'
	| 'notesnook'
	| 'standard-notes';

type PngLogoId = 'noura' | 'apple-notes' | 'typora';
type SvgLogoId = Exclude<LogoId, PngLogoId>;

interface BrandSide {
	logo: LogoId;
	label: string;
}

interface ComparisonCover {
	id: string;
	type: 'comparison';
	variant: number;
	left: BrandSide;
	right: BrandSide;
}

interface TitleCover {
	id: string;
	type: 'title';
	lang: 'en' | 'fr' | 'es';
	variant: number;
	lines: ReadonlyArray<string>;
}

interface SceneCover {
	id: string;
	type: 'scene';
	variant: number;
	scene: SceneId;
}

type CoverEntry = ComparisonCover | TitleCover | SceneCover;

interface Manifest {
	width: number;
	height: number;
	covers: ReadonlyArray<CoverEntry>;
}

const LOGO_COLORS: Record<SvgLogoId, string> = {
	obsidian: '#7C3AED',
	notion: '#0F0F10',
	joplin: '#1071D3',
	logseq: '#4EA3A3',
	trilium: '#16161A',
	clickup: '#7B68EE',
	craft: '#030302',
	evernote: '#00A82D',
	onenote: '#7719AA',
	anytype: '#FF6A7B',
	capacities: '#0F0F10',
	bear: '#DD4C4F',
	affine: '#1E96EB',
	appflowy: '#00B5FF',
	upnote: '#227CFF',
	notesnook: '#008837',
	'standard-notes': '#086DD6',
};

const LOGO_SCALES: Record<LogoId, number> = {
	noura: 68,
	obsidian: 48,
	notion: 48,
	joplin: 46,
	logseq: 48,
	trilium: 50,
	clickup: 48,
	craft: 46,
	evernote: 48,
	onenote: 50,
	'apple-notes': 66,
	anytype: 46,
	capacities: 50,
	bear: 50,
	typora: 68,
	affine: 48,
	appflowy: 48,
	upnote: 50,
	notesnook: 46,
	'standard-notes': 52,
};

function escapeHtml(text: string): string {
	return text
		.replaceAll('&', '&amp;')
		.replaceAll('<', '&lt;')
		.replaceAll('>', '&gt;')
		.replaceAll('"', '&quot;');
}

function buildDappledOverlay(variant: number): string {
	const layouts = [
		`
		<g fill="#2c2a3a" opacity="0.082" filter="url(#softShadow)">
			<ellipse cx="45" cy="95" rx="220" ry="92" transform="rotate(-24 45 95)" />
			<ellipse cx="-20" cy="240" rx="190" ry="70" transform="rotate(14 -20 240)" />
			<ellipse cx="145" cy="575" rx="240" ry="95" transform="rotate(-12 145 575)" />
			<ellipse cx="1140" cy="80" rx="230" ry="98" transform="rotate(26 1140 80)" />
			<ellipse cx="1225" cy="255" rx="190" ry="78" transform="rotate(-18 1225 255)" />
			<ellipse cx="1090" cy="545" rx="250" ry="102" transform="rotate(16 1090 545)" />
		</g>
		<g fill="#2c2a3a" opacity="0.038" filter="url(#leafBlur)">
			<path d="M-40,120 C70,40 165,65 255,10 C190,125 90,185 -40,210 Z" />
			<path d="M-30,360 C55,320 120,340 190,295 C140,395 60,445 -30,460 Z" />
			<path d="M1240,160 C1120,105 1030,135 950,70 C1005,190 1105,245 1240,265 Z" />
			<path d="M1240,415 C1130,365 1045,390 960,335 C1015,445 1110,505 1240,520 Z" />
		</g>`,
		`
		<g fill="#2c2a3a" opacity="0.082" filter="url(#softShadow)">
			<ellipse cx="110" cy="35" rx="255" ry="92" transform="rotate(-14 110 35)" />
			<ellipse cx="-25" cy="330" rx="195" ry="88" transform="rotate(20 -25 330)" />
			<ellipse cx="1190" cy="145" rx="225" ry="95" transform="rotate(22 1190 145)" />
			<ellipse cx="1040" cy="595" rx="270" ry="105" transform="rotate(-10 1040 595)" />
			<ellipse cx="65" cy="560" rx="185" ry="84" transform="rotate(18 65 560)" />
		</g>
		<g fill="#2c2a3a" opacity="0.036" filter="url(#leafBlur)">
			<path d="M-30,60 C80,0 175,35 280,-10 C205,95 95,155 -30,175 Z" />
			<path d="M-40,490 C70,425 160,465 245,405 C180,520 85,575 -40,600 Z" />
			<path d="M1240,75 C1135,25 1045,70 965,10 C1025,125 1125,180 1240,205 Z" />
			<path d="M1240,340 C1150,285 1070,320 995,265 C1050,375 1135,435 1240,455 Z" />
		</g>`,
		`
		<g fill="#2c2a3a" opacity="0.082" filter="url(#softShadow)">
			<ellipse cx="18" cy="185" rx="215" ry="90" transform="rotate(19 18 185)" />
			<ellipse cx="195" cy="605" rx="260" ry="96" transform="rotate(-16 195 605)" />
			<ellipse cx="1075" cy="40" rx="250" ry="94" transform="rotate(14 1075 40)" />
			<ellipse cx="1210" cy="365" rx="210" ry="92" transform="rotate(-22 1210 365)" />
			<ellipse cx="895" cy="615" rx="200" ry="82" transform="rotate(12 895 615)" />
		</g>
		<g fill="#2c2a3a" opacity="0.036" filter="url(#leafBlur)">
			<path d="M-30,155 C65,90 155,125 235,60 C180,175 85,235 -30,260 Z" />
			<path d="M1230,210 C1110,155 1020,195 935,130 C995,245 1095,305 1230,325 Z" />
			<path d="M-20,420 C70,370 150,400 225,350 C175,455 85,510 -20,535 Z" />
		</g>`,
		`
		<g fill="#2c2a3a" opacity="0.082" filter="url(#softShadow)">
			<ellipse cx="75" cy="65" rx="235" ry="96" transform="rotate(-20 75 65)" />
			<ellipse cx="-10" cy="445" rx="225" ry="90" transform="rotate(16 -10 445)" />
			<ellipse cx="1165" cy="110" rx="235" ry="92" transform="rotate(24 1165 110)" />
			<ellipse cx="1125" cy="520" rx="255" ry="100" transform="rotate(-14 1125 520)" />
			<ellipse cx="320" cy="-25" rx="210" ry="70" transform="rotate(8 320 -25)" />
		</g>
		<g fill="#2c2a3a" opacity="0.038" filter="url(#leafBlur)">
			<path d="M-30,90 C85,35 170,70 250,15 C195,125 95,180 -30,200 Z" />
			<path d="M1240,145 C1130,90 1045,125 965,65 C1025,180 1120,235 1240,260 Z" />
			<path d="M1230,455 C1120,405 1040,435 965,380 C1020,490 1110,545 1230,570 Z" />
		</g>`,
	];

	return `
	<svg class="backdrop-svg" viewBox="0 0 1200 630" width="1200" height="630" aria-hidden="true">
		<defs>
			<filter id="softShadow" x="-30%" y="-30%" width="160%" height="160%">
				<feGaussianBlur stdDeviation="42" />
			</filter>
			<filter id="leafBlur" x="-30%" y="-30%" width="160%" height="160%">
				<feGaussianBlur stdDeviation="20" />
			</filter>
			<filter id="grain">
				<feTurbulence type="fractalNoise" baseFrequency="0.85" numOctaves="3" stitchTiles="stitch" />
				<feColorMatrix type="saturate" values="0" />
			</filter>
		</defs>
		${layouts[variant % layouts.length]}
		<rect x="0" y="0" width="1200" height="630" filter="url(#grain)" opacity="0.022" />
	</svg>`;
}

function renderHtml(
	cover: CoverEntry,
	fontLatinB64: string,
	fontLatinExtB64: string,
	logoMarkup: Record<LogoId, string>,
	nouraDataUrl: string,
): string {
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

	let bodyContent = '';
	if (cover.type === 'comparison') {
		const maxLen = Math.max(cover.left.label.length, cover.right.label.length);
		const labelSize = maxLen >= 13 ? 42 : 46;
		bodyContent = `
		<div class="comparison">
			<div class="brand">
				<div class="tile">${logoMarkup[cover.left.logo]}</div>
				<span class="brand-name" style="font-size: ${labelSize}px">${escapeHtml(cover.left.label)}</span>
			</div>
			<span class="vs">vs</span>
			<div class="brand">
				<div class="tile">${logoMarkup[cover.right.logo]}</div>
				<span class="brand-name" style="font-size: ${labelSize}px">${escapeHtml(cover.right.label)}</span>
			</div>
		</div>`;
	} else if (cover.type === 'title') {
		const longest = Math.max(...cover.lines.map((line) => line.length));
		const fontSize = longest >= 25 ? 58 : longest >= 22 ? 62 : 66;
		bodyContent = `
		<div class="title-wrap">
			<h1 class="title" style="font-size: ${fontSize}px">
				${cover.lines.map((line) => `<span class="title-line">${escapeHtml(line)}</span>`).join('\n')}
			</h1>
		</div>`;
	} else {
		bodyContent = renderScene(cover.scene, { nouraDataUrl });
	}

	return `<!doctype html>
<html lang="${cover.type === 'title' ? cover.lang : 'en'}">
<head>
<meta charset="utf-8" />
<style>
	${fontFaces}
	* {
		box-sizing: border-box;
		margin: 0;
		padding: 0;
	}
	html, body {
		width: 1200px;
		height: 630px;
		overflow: hidden;
		font-family: 'Manrope Variable', sans-serif;
		-webkit-font-smoothing: antialiased;
	}
	.canvas {
		position: relative;
		width: 1200px;
		height: 630px;
		display: flex;
		align-items: center;
		justify-content: center;
		/* Uses only Noura's existing light surface palette from global.css */
		background:
			radial-gradient(65% 75% at 50% 48%, rgba(255, 255, 255, 0.56) 0%, rgba(249, 248, 255, 0.25) 48%, rgba(244, 242, 255, 0) 100%),
			radial-gradient(52% 62% at 12% 14%, #f9f8ff 0%, rgba(249, 248, 255, 0) 72%),
			radial-gradient(54% 64% at 88% 84%, #e5e5ff 0%, rgba(229, 229, 255, 0) 72%),
			linear-gradient(155deg, #f4f2ff 0%, #f1efff 40%, #efedff 74%, #e5e5ff 100%);
	}
	.backdrop-svg {
		position: absolute;
		inset: 0;
		width: 1200px;
		height: 630px;
		pointer-events: none;
	}
	.vignette {
		position: absolute;
		inset: 0;
		box-shadow: inset 0 0 0 1px rgba(233, 232, 239, 0.7);
		pointer-events: none;
	}
	.comparison {
		position: relative;
		z-index: 2;
		display: flex;
		align-items: center;
		justify-content: center;
		gap: 36px;
		max-width: 1080px;
		padding: 0 32px;
	}
	.brand {
		display: flex;
		align-items: center;
		gap: 20px;
		flex-shrink: 0;
	}
	.tile {
		width: 90px;
		height: 90px;
		border-radius: 24px;
		background: rgba(255, 255, 255, 0.96);
		border: 1px solid rgba(233, 232, 239, 0.95);
		box-shadow:
			0 14px 32px rgba(44, 42, 58, 0.09),
			0 2px 6px rgba(44, 42, 58, 0.045),
			inset 0 1px 0 #ffffff;
		display: flex;
		align-items: center;
		justify-content: center;
		flex-shrink: 0;
	}
	.tile svg {
		display: block;
	}
	.tile img {
		display: block;
		object-fit: contain;
	}
	.brand-name {
		font-weight: 660;
		letter-spacing: -0.04em;
		line-height: 1.08;
		color: #0f0f10;
		white-space: nowrap;
	}
	.vs {
		font-size: 27px;
		font-weight: 500;
		letter-spacing: -0.015em;
		color: #636161;
		margin: 0 6px;
		flex-shrink: 0;
		transform: translateY(1px);
	}
	.title-wrap {
		position: relative;
		z-index: 2;
		max-width: 980px;
		padding: 0 48px;
		text-align: center;
	}
	.title {
		font-weight: 660;
		letter-spacing: -0.045em;
		line-height: 1.1;
		color: #0f0f10;
	}
	.title-line {
		display: block;
		white-space: nowrap;
	}
	${SCENE_CSS}
</style>
</head>
<body>
	<div class="canvas">
		${buildDappledOverlay(cover.variant)}
		${bodyContent}
		<div class="vignette"></div>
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
		throw new Error(
			`Command failed (${exitCode}): ${cmd.join(' ')}\n${stderr.trim()}`,
		);
	}
}

async function main(): Promise<void> {
	const manifest = JSON.parse(await readFile(MANIFEST_PATH, 'utf8')) as Manifest;
	const filter = process.argv[2];
	const covers = filter
		? manifest.covers.filter((cover) => cover.id.includes(filter))
		: manifest.covers;

	if (covers.length === 0) {
		throw new Error(`No covers matched filter: ${filter}`);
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

	const [fontLatinBuf, fontLatinExtBuf, nouraPngBuf, appleNotesPngBuf, typoraPngBuf] =
		await Promise.all([
			readFile(FONT_LATIN_PATH),
			readFile(FONT_LATIN_EXT_PATH),
			readFile(join(LOGOS_DIR, 'noura.png')),
			readFile(join(LOGOS_DIR, 'apple-notes.png')),
			readFile(join(LOGOS_DIR, 'typora.png')),
		]);

	const fontLatinB64 = fontLatinBuf.toString('base64');
	const fontLatinExtB64 = fontLatinExtBuf.toString('base64');
	const nouraB64 = nouraPngBuf.toString('base64');
	const appleNotesB64 = appleNotesPngBuf.toString('base64');
	const typoraB64 = typoraPngBuf.toString('base64');

	const svgLogoIds: ReadonlyArray<SvgLogoId> = [
		'obsidian',
		'notion',
		'joplin',
		'logseq',
		'trilium',
		'clickup',
		'craft',
		'evernote',
		'onenote',
		'anytype',
		'capacities',
		'bear',
		'affine',
		'appflowy',
		'upnote',
		'notesnook',
		'standard-notes',
	];

	const nouraDataUrl = `data:image/png;base64,${nouraB64}`;

	const logoMarkup: Record<LogoId, string> = {
		noura: `<img src="${nouraDataUrl}" width="${LOGO_SCALES.noura}" height="${LOGO_SCALES.noura}" alt="" />`,
		'apple-notes': `<img src="data:image/png;base64,${appleNotesB64}" width="${LOGO_SCALES['apple-notes']}" height="${LOGO_SCALES['apple-notes']}" alt="" />`,
		typora: `<img src="data:image/png;base64,${typoraB64}" width="${LOGO_SCALES.typora}" height="${LOGO_SCALES.typora}" alt="" />`,
		obsidian: '',
		notion: '',
		joplin: '',
		logseq: '',
		trilium: '',
		clickup: '',
		craft: '',
		evernote: '',
		onenote: '',
		anytype: '',
		capacities: '',
		bear: '',
		affine: '',
		appflowy: '',
		upnote: '',
		notesnook: '',
		'standard-notes': '',
	};

	const FORCE_FILL_IDS: ReadonlySet<SvgLogoId> = new Set(['standard-notes']);
	const CURRENT_COLOR_IDS: ReadonlySet<SvgLogoId> = new Set(['capacities']);

	for (const id of svgLogoIds) {
		const rawSvg = await readFile(join(LOGOS_DIR, `${id}.svg`), 'utf8');
		const size = LOGO_SCALES[id];
		const color = LOGO_COLORS[id];
		logoMarkup[id] = rawSvg.replace(/<svg\b([^>]*)>/, (_match, attrs: string) => {
			let updated = attrs;
			const hasWidth = /\bwidth=/i.test(updated);
			if (hasWidth) {
				updated = updated
					.replace(/\bwidth="[^"]*"/i, `width="${size}"`)
					.replace(/\bheight="[^"]*"/i, `height="${size}"`);
			} else {
				updated = ` width="${size}" height="${size}"${updated}`;
			}
			if (FORCE_FILL_IDS.has(id)) {
				updated = /\bfill=/i.test(updated)
					? updated.replace(/\bfill="[^"]*"/i, `fill="${color}"`)
					: ` fill="${color}"${updated}`;
			} else if (CURRENT_COLOR_IDS.has(id)) {
				updated = ` style="color:${color}"${updated}`;
			} else if (!hasWidth && !/\bfill=/i.test(updated)) {
				updated = ` fill="${color}"${updated}`;
			}
			return `<svg${updated}>`;
		});
	}

	await mkdir(OUT_DIR, { recursive: true });
	const workDir = await mkdtemp(join(tmpdir(), 'noura-blog-covers-'));

	try {
		for (const cover of covers) {
			const htmlPath = join(workDir, `${cover.id}.html`);
			const pngPath = join(workDir, `${cover.id}.png`);
			const webpPath = join(OUT_DIR, `${cover.id}.webp`);

			const html = renderHtml(
				cover,
				fontLatinB64,
				fontLatinExtB64,
				logoMarkup,
				nouraDataUrl,
			);
			await writeFile(htmlPath, html, 'utf8');

			await runCommand([
				browserPath,
				'--headless=new',
				'--disable-gpu',
				'--no-first-run',
				'--no-default-browser-check',
				'--hide-scrollbars',
				'--force-device-scale-factor=1',
				`--window-size=${manifest.width},${manifest.height}`,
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

			console.log(`Generated ${cover.id}.webp`);
		}
	} finally {
		await rm(workDir, { recursive: true, force: true });
	}
}

main().catch((error) => {
	console.error(error);
	process.exit(1);
});
