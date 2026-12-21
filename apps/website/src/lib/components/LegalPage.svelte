<script lang="ts">
	import type { Snippet } from 'svelte';
	import { Separator } from '$lib/components/ui/separator';
	import SeoHead from '$lib/components/SeoHead.svelte';
	import { breadcrumbSchema } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';
	import type { Locale } from '$lib/i18n';

	let {
		title,
		seoTitle,
		description,
		path,
		locale = 'en',
		children,
	}: {
		title: string;
		seoTitle?: string;
		description: string;
		path: string;
		locale?: Locale;
		children: Snippet;
	} = $props();

	const words: Record<
		Locale,
		{ kicker: string; effective: string; dateLocale: string }
	> = {
		en: { kicker: 'Legal', effective: 'Effective', dateLocale: 'en-US' },
		fr: {
			kicker: 'Juridique',
			effective: 'En vigueur le',
			dateLocale: 'fr-CA',
		},
		es: {
			kicker: 'Legal',
			effective: 'Vigente desde el',
			dateLocale: 'es-ES',
		},
	};
	const t = $derived(words[locale]);

	const homeUrlByLocale: Record<Locale, string> = {
		en: siteConfig.marketingUrl,
		fr: `${siteConfig.marketingUrl}fr/`,
		es: `${siteConfig.marketingUrl}es/`,
	};

	const effectiveDate = siteConfig.legal.effectiveDate;
	const effectiveLabel = $derived(
		new Date(`${effectiveDate}T00:00:00Z`).toLocaleDateString(t.dateLocale, {
			dateStyle: 'long',
			timeZone: 'UTC',
		}),
	);
	const canonical = $derived(`${siteConfig.marketingUrl}${path}`);
	const homeUrl = $derived(homeUrlByLocale[locale]);
	const schemas = $derived([
		breadcrumbSchema([
			{ name: 'Noura', url: homeUrl },
			{ name: title, url: canonical },
		]),
	]);
</script>

<SeoHead
	title={seoTitle ?? `${title} · Noura`}
	{description}
	{canonical}
	{locale}
	{schemas}
/>

<main id="main" class="mx-auto max-w-[760px] px-6 py-20 md:py-24">
	<header class="flex flex-col items-start gap-3">
		<p class="m-0 text-sm font-bold text-brand">{t.kicker}</p>
		<h1
			class="m-0 text-[clamp(36px,5vw,54px)] leading-[1.06] font-[560] tracking-[-0.045em] text-foreground"
		>
			{title}
		</h1>
		<p class="m-0 text-sm text-muted-foreground">
			{t.effective} <time datetime={effectiveDate}>{effectiveLabel}</time>
		</p>
	</header>

	<Separator class="my-10" />

	<article class="legal-prose">
		{@render children()}
	</article>
</main>

<style>
	.legal-prose {
		color: var(--foreground);
		font-size: 16px;
		line-height: 1.72;
	}
	.legal-prose :global(h2) {
		margin: 44px 0 12px;
		color: var(--foreground);
		font-size: 22px;
		line-height: 1.3;
		letter-spacing: -0.02em;
		font-weight: 680;
	}
	.legal-prose :global(h3) {
		margin: 28px 0 8px;
		color: var(--foreground);
		font-size: 17px;
		font-weight: 680;
	}
	.legal-prose :global(p),
	.legal-prose :global(ul) {
		margin: 0 0 16px;
		color: var(--muted-foreground);
	}
	.legal-prose :global(strong) {
		color: var(--foreground);
	}
	.legal-prose :global(ul) {
		list-style: disc;
		padding-left: 22px;
	}
	.legal-prose :global(li + li) {
		margin-top: 6px;
	}
	.legal-prose :global(a) {
		color: var(--brand);
		text-decoration: underline;
		text-underline-offset: 3px;
	}
	.legal-prose :global(table) {
		width: 100%;
		margin: 8px 0 20px;
		border-collapse: collapse;
		font-size: 15px;
	}
	.legal-prose :global(th),
	.legal-prose :global(td) {
		padding: 10px 12px 10px 0;
		border-bottom: 1px solid var(--border);
		text-align: left;
		vertical-align: top;
	}
	.legal-prose :global(th) {
		color: var(--foreground);
		font-weight: 680;
	}
	.legal-prose :global(td) {
		color: var(--muted-foreground);
	}
	.legal-prose :global(.note) {
		padding: 14px 18px;
		border-radius: var(--radius-lg);
		border: 1px solid var(--border);
		background: var(--secondary);
		color: var(--foreground);
		font-size: 15px;
	}
	@media (max-width: 600px) {
		.legal-prose :global(table) {
			display: block;
			overflow-x: auto;
		}
	}
</style>
