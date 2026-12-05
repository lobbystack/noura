/**
 * Plain-text versions of the site for AI assistants and agents: `/llms.txt`
 * and `/pricing.md`. They read the same facts as the pages, so a price or
 * limit changes everywhere at once.
 */
import {
	charge,
	formatSize,
	formatUsd,
	plans,
	plus100,
	type Plan,
} from '$lib/plans';
import { pricingCopy } from '$lib/pricing-copy';
import { siteConfig } from '$lib/site-config';
import { longDate, type Release } from '$lib/server/release';

const site = siteConfig.marketingUrl;
const docs = `${siteConfig.githubUrl}/blob/main/docs`;
const copy = pricingCopy.en;
const usd = (amount: number) => formatUsd(amount, 'en');
const size = (mb: number) => formatSize(mb, 'en');
const link = (label: string, url: string) => `[${label}](${url})`;

/** The ten providers that take a key, in the order Settings lists them. */
const keyProviders = [
	'OpenAI',
	'Anthropic',
	'Google Gemini',
	'Groq',
	'DeepSeek',
	'xAI',
	'Together AI',
	'Fireworks AI',
	'Cohere',
	'OpenRouter',
];

const price = (plan: Plan) =>
	plan.monthly.month === 0
		? `${usd(0)}`
		: `${usd(plan.monthly.year)} a month billed yearly (${usd(charge(plan.monthly, 'year'))} a year), or ${usd(plan.monthly.month)} billed monthly`;

function planSection(plan: Plan) {
	const words = copy.plans[plan.key];
	const storage = plan.storageUpgradeMb
		? `${size(plan.storageMb)}, or ${size(plan.storageUpgradeMb)} for ${usd(plus100.monthly.year)} a month billed yearly (${usd(charge(plus100.monthly, 'year'))} a year) or ${usd(plus100.monthly.month)} billed monthly`
		: size(plan.storageMb);
	return [
		`## ${words.name}`,
		'',
		words.summary,
		'',
		`- Price: ${price(plan)}`,
		`- Synced workspaces you own: ${plan.workspaces}`,
		`- Storage: ${storage}`,
		`- Largest file: ${size(plan.fileMb)}`,
		`- Members per workspace: ${plan.members}`,
		'- Devices: unlimited',
	].join('\n');
}

const saleTerm = (term: string) =>
	copy.sale.find((entry) => entry.term === term)?.detail ?? '';

export function pricingMarkdown() {
	return [
		'# noura pricing',
		'',
		'The noura desktop app is free and open source under the MIT license. It works offline, with no account. The plans below are for optional end-to-end encrypted sync through the hosted sync server. You can also run the sync server yourself for free.',
		'',
		'Prices are in US dollars, per person. Sales tax or VAT comes on top where it applies.',
		'',
		...plans.flatMap((plan) => [planSection(plan), '']),
		`## ${copy.includedHeading}`,
		'',
		...copy.included.map((item) => `- ${item}`),
		'',
		'## Billing',
		'',
		`- Renewal: ${saleTerm('Billing and renewal')}`,
		`- Cancellation: ${saleTerm('Cancellation')}`,
		`- Refunds: ${saleTerm('Refunds')}`,
		'',
		'## Links',
		'',
		`- ${link('Pricing page', `${site}pricing/`)}`,
		`- ${link('Subscription terms', `${site}terms/#subscriptions`)}`,
		`- ${link('Self-hosting guide', siteConfig.selfHostingUrl)}`,
		`- ${link('Download the app', `${site}#download`)}`,
		'',
	].join('\n');
}

export function llmsText(release: Release | null) {
	const [free, standard, plus] = plans;
	const version = release
		? `- Latest version: ${release.version}, released ${longDate(release.date)}. ${link('Release notes', release.url)}`
		: `- Releases: ${link('GitHub releases', siteConfig.releasesUrl)}`;
	return [
		'# noura',
		'',
		'> noura is a free, open-source desktop app for Markdown notes, tasks, projects, a calendar, and AI chat. It saves your work as plain Markdown files in a folder you choose, works offline without an account, and runs on macOS, Windows, and Linux.',
		'',
		`noura is made by ${siteConfig.legal.entity} in ${siteConfig.legal.region}. The app is an early alpha.`,
		'',
		'## Key facts',
		'',
		`- Price: the app is free. Optional end-to-end encrypted sync has a ${copy.plans.free.name} plan (${size(free.storageMb)}), ${copy.plans.standard.name} from ${usd(standard.monthly.year)} a month, and ${copy.plans.plus.name} from ${usd(plus.monthly.year)} a month.`,
		`- License: MIT. Source code: ${siteConfig.githubUrl}`,
		`- Platforms: ${siteConfig.downloads.map((download) => `${download.platform} (${download.detail})`).join(', ')}.`,
		version,
		'- Files: each note, task, and project is a Markdown file with YAML frontmatter. Other apps can edit, move, or rename them, and noura picks up the change.',
		'- Index: noura keeps a local SQLite search index. Delete it and noura rebuilds it from the files.',
		'- Plugins: tasks, projects, calendar, and AI are plugins you turn on for each workspace. Plugins run as sandboxed WebAssembly components, and you can write your own in TypeScript or Rust.',
		`- AI chat: use a key from ${keyProviders.slice(0, -1).join(', ')}, or ${keyProviders.at(-1)}. You can also run a local model through Ollama, or sign in with a ChatGPT plan. Keys stay in the operating system's credential store.`,
		'- Orbs: agents you describe in a file. They run on a schedule or when an event happens, such as a meeting ending.',
		'- MCP: noura includes a Model Context Protocol server, so MCP clients such as Claude Desktop and Cursor can read and edit notes, tasks, and projects.',
		'- Sync: optional and end-to-end encrypted. The server stores ciphertext. You can host the sync server yourself.',
		'- Privacy: the app sends no analytics or crash reports, and the website runs no analytics.',
		'',
		'## Pages',
		'',
		`- ${link('Home', site)}: features, FAQ, and downloads`,
		`- ${link('Pricing', `${site}pricing/`)}: sync plans`,
		`- ${link('Pricing in Markdown', `${site}pricing.md`)}`,
		`- ${link('Privacy policy', `${site}privacy/`)}`,
		`- ${link('Terms', `${site}terms/`)}`,
		'',
		'## Docs',
		'',
		`- ${link('README', siteConfig.githubUrl)}: overview and building from source`,
		`- ${link('Workspace format', `${docs}/workspace-format/v1.md`)}: how noura lays out files and frontmatter`,
		`- ${link('Write a plugin in TypeScript', `${docs}/plugins/README.md`)}`,
		`- ${link('Write a plugin in Rust', `${docs}/plugins/rust.md`)}`,
		`- ${link('Run your own sync server', siteConfig.selfHostingUrl)}`,
		'',
		'## Optional',
		'',
		`- ${link('Local core architecture', `${docs}/architecture/local-core.md`)}`,
		`- ${link('AI runtime architecture', `${docs}/architecture/ai-runtime.md`)}`,
		`- ${link('Sync protocol', `${docs}/workspace-format/sync-v2.md`)}`,
		`- ${link('Security policy', `${siteConfig.githubUrl}/blob/main/SECURITY.md`)}`,
		'',
	].join('\n');
}
