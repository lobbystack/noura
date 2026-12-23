/**
 * Plain-text versions of the site for AI assistants and agents: `/llms.txt`
 * and `/pricing.md`. They read the same facts as the pages, so a price,
 * product slug, or release date changes everywhere at once.
 */
import { blogPosts, blogSlugs } from '$lib/blog-posts';
import type { DocMeta } from '$lib/docs-types';
import {
	charge,
	formatSize,
	formatUsd,
	plans,
	plus100,
	type Plan,
} from '$lib/plans';
import { pricingCopy } from '$lib/pricing-copy';
import { productPages, productSlugs } from '$lib/product-pages';
import { SITE_UPDATED_ISO } from '$lib/seo';
import { longDate, type Release } from '$lib/server/release';
import { siteConfig } from '$lib/site-config';
import { solutionPages, solutionSlugs } from '$lib/solution-pages';

const site = siteConfig.marketingUrl;
const docs = `${siteConfig.githubUrl}/blob/main/docs`;
const copy = pricingCopy.en;
const usd = (amount: number) => formatUsd(amount, 'en');
const size = (mb: number) => formatSize(mb, 'en');
const link = (label: string, url: string) => `[${label}](${url})`;

/** How /llms.txt describes the AI providers Noura connects to. */
const providerSummary =
	'300+ providers through models.dev (including OpenAI, Anthropic, Google Gemini, Groq, DeepSeek, xAI, Mistral, Together AI, Fireworks AI, Cohere and OpenRouter), a server at an address you set';

const price = (plan: Plan) =>
	plan.monthly.month === 0
		? `${usd(0)}`
		: `${usd(plan.monthly.year)}/mo billed yearly (${usd(charge(plan.monthly, 'year'))}/yr), or ${usd(plan.monthly.month)}/mo billed monthly`;

function planSection(plan: Plan) {
	const words = copy.plans[plan.key];
	const storage = plan.storageUpgradeMb
		? `${size(plan.storageMb)}, or ${size(plan.storageUpgradeMb)} for ${usd(plus100.monthly.year)}/mo billed yearly (${usd(charge(plus100.monthly, 'year'))}/yr) or ${usd(plus100.monthly.month)}/mo billed monthly`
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
		'- End-to-end encryption: included',
	].join('\n');
}

const saleTerm = (term: string) =>
	copy.sale.find((entry) => entry.term === term)?.detail ?? '';

export function pricingMarkdown() {
	const [free, standard, plus] = plans;
	return [
		'# Noura Pricing Specification',
		'',
		`> Machine-readable pricing and plan specification for Noura (${site}pricing/).`,
		'',
		`- **Last updated:** ${SITE_UPDATED_ISO}`,
		'- **Currency:** USD (all hosted sync prices listed in US dollars, before applicable taxes)',
		`- **Seller:** ${siteConfig.legal.entity} (${siteConfig.legal.region}) · ${siteConfig.legal.contactEmail}`,
		`- **Merchant of Record:** ${siteConfig.legal.paymentProcessor}`,
		'- **Desktop App License:** MIT (free forever, no account required)',
		'- **Sync Server License:** MIT (free to self-host on your own infrastructure)',
		'',
		'## Summary Table (Optional Hosted End-to-End Encrypted Sync)',
		'',
		'| Plan | Yearly Billing | Monthly Billing | Workspaces | Storage | Largest File | Members | Devices | E2EE |',
		'| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |',
		`| **${copy.plans.free.name}** | ${usd(0)}/yr (${usd(0)}/mo) | ${usd(0)}/mo | ${free.workspaces} | ${size(free.storageMb)} | ${size(free.fileMb)} | Up to ${free.members} | Unlimited | Included |`,
		`| **${copy.plans.standard.name}** | ${usd(charge(standard.monthly, 'year'))}/yr (${usd(standard.monthly.year)}/mo) | ${usd(standard.monthly.month)}/mo | ${standard.workspaces} | ${size(standard.storageMb)} | ${size(standard.fileMb)} | Up to ${standard.members} | Unlimited | Included |`,
		`| **${copy.plans.plus.name} (${size(plus.storageMb)})** | ${usd(charge(plus.monthly, 'year'))}/yr (${usd(plus.monthly.year)}/mo) | ${usd(plus.monthly.month)}/mo | ${plus.workspaces} | ${size(plus.storageMb)} | ${size(plus.fileMb)} | Up to ${plus.members} | Unlimited | Included |`,
		`| **${copy.plans.plus.name} (${size(plus.storageUpgradeMb ?? plus.storageMb)})** | ${usd(charge(plus100.monthly, 'year'))}/yr (${usd(plus100.monthly.year)}/mo) | ${usd(plus100.monthly.month)}/mo | ${plus.workspaces} | ${size(plus.storageUpgradeMb ?? plus.storageMb)} | ${size(plus.fileMb)} | Up to ${plus.members} | Unlimited | Included |`,
		'',
		...plans.flatMap((plan) => [planSection(plan), '']),
		`## ${copy.includedHeading}`,
		'',
		...copy.included.map((item) => `- ${item}`),
		'',
		'## Billing & Refunds',
		'',
		`- Renewal: ${saleTerm('Billing and renewal')}`,
		`- Cancellation: ${saleTerm('Cancellation')}`,
		`- Refunds: ${saleTerm('Refunds')}`,
		`- Hosted infrastructure: ${siteConfig.legal.syncHost} (${siteConfig.legal.syncRegion}), storing ciphertext only.`,
		'',
		'## Links',
		'',
		`- ${link('Pricing page', `${site}pricing/`)}`,
		`- ${link('French pricing page', `${site}fr/pricing/`)}`,
		`- ${link('Spanish pricing page', `${site}es/pricing/`)}`,
		`- ${link('Subscription terms', `${site}terms/#subscriptions`)}`,
		`- ${link('Privacy policy', `${site}privacy/`)}`,
		`- ${link('Self-hosting guide', siteConfig.selfHostingUrl)}`,
		`- ${link('Download the app', `${site}#download`)}`,
		'',
	].join('\n');
}

export function llmsText(
	release: Release | null,
	docPages: ReadonlyArray<DocMeta> = [],
) {
	const [free, standard, plus] = plans;
	const version = release
		? `- **Latest version:** ${release.version}, released ${longDate(release.date)}. ${link('Release notes', release.url)}`
		: `- **Releases:** ${link('GitHub releases', siteConfig.releasesUrl)}`;

	const productLinks = productSlugs.map((slug) => {
		const page = productPages[slug].en;
		return `- ${link(page.name, `${site}product/${slug}/`)}: ${page.shortSummary}`;
	});

	const solutionLinks = solutionSlugs.map((slug) => {
		const page = solutionPages[slug].en;
		return `- ${link(page.name, `${site}solutions/${slug}/`)}: ${page.shortSummary}`;
	});

	const blogLinks = blogSlugs.map((slug) => {
		const post = blogPosts[slug].en;
		return `- ${link(post.title, `${site}blog/${slug}/`)}: ${post.description}`;
	});

	const docLinks = docPages
		.filter((doc) => doc.slug !== '')
		.map((doc) =>
			doc.description
				? `- ${link(doc.title, new URL(doc.href, site).href)}: ${doc.description}`
				: `- ${link(doc.title, new URL(doc.href, site).href)}`,
		);
	const selfHostingDoc = docPages.find(
		(doc) => doc.slug === 'self-hosting/overview',
	);
	const selfHostingTarget = selfHostingDoc
		? new URL(selfHostingDoc.href, site).href
		: siteConfig.selfHostingUrl;

	return [
		'# Noura',
		'',
		'> The open workspace for teams and AI agents. One MIT open-source, local-first Markdown folder where notes, tasks, projects, calendar, voice, interactive Chat, and long-running autonomous Orbs live as ordinary files on disk you own forever.',
		'',
		`Made by ${siteConfig.legal.entity} in ${siteConfig.legal.region} (${siteConfig.legal.contactEmail}). English: ${site} · French: ${site}fr/ · Spanish: ${site}es/`,
		'',
		'## Core Facts',
		'',
		`- **Price:** The desktop app is free forever under the MIT license with zero AI credit markup. Optional end-to-end encrypted sync has a ${copy.plans.free.name} plan (${size(free.storageMb)}, up to ${free.members} members), ${copy.plans.standard.name} from ${usd(standard.monthly.year)}/mo (${size(standard.storageMb)}, up to ${standard.members} members), and ${copy.plans.plus.name} from ${usd(plus.monthly.year)}/mo (${size(plus.storageMb)} or ${size(plus.storageUpgradeMb ?? plus.storageMb)}, ${plus.workspaces} workspaces). You can also self-host the MIT sync server on your own machine or cloud.`,
		`- **License:** MIT. Source code: ${siteConfig.githubUrl}`,
		`- **Platforms:** ${siteConfig.downloads.map((download) => `${download.platform} (${download.detail})`).join(', ')}.`,
		version,
		'- **Files:** Every note, task, project brief, transcript, calendar record, and agent memory file lives as plain Markdown on disk. External editors, Git, and scripts can edit, move, or rename files freely.',
		'- **Local cache:** Local search caches are completely disposable; delete them at any time and Noura rebuilds the exact workspace state from your Markdown files on disk.',
		'- **Plugins:** Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs ship as optional, replaceable sandboxed plugins with user-approved per-plugin capabilities. Describe any tool or app in Chat to build and install a custom plugin offline with zero developer setup, or author plugins directly in Rust or TypeScript. The same plugin boundary is designed to expand toward future team communication plugins.',
		`- **Chat, Orbs & Two-Way MCP:** Chat is an interactive sandboxed harness on your open folder; Orbs are proactive long-running autonomous agents defined as Markdown files with schedules, file watchers, persistent memory, OS sandboxing, device-signed approval gates, and remote mobile review. Bring keys stored in your OS keychain for ${providerSummary}, sign in with ChatGPT Plus or Pro, or run local Ollama models offline with zero token markup. Outbound Code Mode MCP lets Chat and Orbs discover and call external tools on demand without flooding context, and the built-in inbound MCP server (\`noura mcp\` / \`noura-mcp\`) connects external coding agents to your workspace.`,
		'',
		'## Machine-Readable Knowledge & Pricing',
		'',
		`- ${link('Full Knowledge Digest (llms-full.txt)', `${site}llms-full.txt`)}: Complete single-file reference covering Noura’s mission, architecture, all ${productSlugs.length} product capabilities, ${solutionSlugs.length} solutions, pricing, privacy guarantees, and FAQs.`,
		`- ${link('Structured Pricing Specification (pricing.md)', `${site}pricing.md`)}: Complete pricing, quotas, billing cycles, refund terms, and self-hosting details in Markdown.`,
		'',
		'## Overview & Company',
		'',
		`- ${link('Home', site)}: Overview of Noura’s open Markdown shared brain for teams and AI agents, built-in plugins, Chat, Orbs, and downloads.`,
		`- ${link('About Noura', `${site}about/`)}: Mission, vision for an open company workspace, local-first principles, and modular plugin architecture.`,
		`- ${link('Pricing', `${site}pricing/`)}: Free MIT desktop app with zero AI credit tax, optional hosted E2EE sync plans for up to 20 members, and self-hosting options.`,
		'',
		'## Product',
		'',
		`- ${link('Product Overview', `${site}product/`)}: Complete architecture overview covering open local files, built-in plugins (Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, Orbs), AI plugin creation, and two-way MCP.`,
		...productLinks,
		'',
		'## Solutions',
		'',
		`- ${link('Solutions Overview', `${site}solutions/`)}: Per-folder workspace setups for small businesses and teams, developers and AI builders, solo makers, students, and privacy-focused setups.`,
		...solutionLinks,
		'',
		'## Blog',
		'',
		`- ${link('Noura Blog', `${site}blog/`)}: Product comparisons, local-first architecture notes, and practical guides.`,
		...blogLinks,
		'',
		'## Documentation',
		'',
		`- ${link('Documentation', `${site}docs/`)}: Guides for using Noura, running Orbs, self-hosting encrypted sync, and building sandboxed plugins.`,
		...docLinks,
		'',
		'## Optional (French, Spanish, Legal & Docs)',
		'',
		`- ${link('Noura en français', `${site}fr/`)}: Complete Canadian French (\`fr-CA\`) version of all site pages and docs.`,
		`- ${link('Noura en español', `${site}es/`)}: Complete Spanish (\`es\`) version of all site pages and docs.`,
		`- ${link('Privacy Policy', `${site}privacy/`)}`,
		`- ${link('Terms and Conditions', `${site}terms/`)}`,
		`- ${link('Cookie Policy', `${site}cookies/`)}`,
		`- ${link('Self-Hosting Guide', selfHostingTarget)}`,
		`- ${link('Plugin Author Docs (GitHub)', `${docs}/plugins/README.md`)}`,
		`- ${link('Workspace Format Spec (GitHub)', `${docs}/workspace-format/`)}`,
		'',
	].join('\n');
}
