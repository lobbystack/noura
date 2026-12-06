<script lang="ts">
	import type { Locale } from '$lib/i18n';
	import { serializeJsonLd, type JsonLd } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';

	let {
		title,
		description,
		canonical,
		locale = 'en',
		ogType = 'website',
		ogImage = `${siteConfig.marketingUrl}og.png`,
		ogImageAlt,
		schemas = [],
	}: {
		title: string;
		description: string;
		canonical: string;
		locale?: Locale;
		ogType?: 'website' | 'article';
		ogImage?: string;
		ogImageAlt?: string;
		schemas?: ReadonlyArray<JsonLd>;
	} = $props();

	const resolvedAlt = $derived(
		ogImageAlt ??
			(locale === 'fr'
				? 'L’application Noura affichant une note Markdown ouverte dans l’éditeur à côté des dossiers de l’espace'
				: 'The Noura desktop app with a Markdown note open beside workspace folders'),
	);

	const ogLocale = $derived(locale === 'fr' ? 'fr_CA' : 'en_US');
	const ogLocaleAlternate = $derived(locale === 'fr' ? 'en_US' : 'fr_CA');

	const jsonLdHtml = $derived(
		schemas
			.map(
				(schema) =>
					`<script type="application/ld+json">${serializeJsonLd(schema)}</` +
					`script>`,
			)
			.join(''),
	);
</script>

<svelte:head>
	<title>{title}</title>
	<meta name="description" content={description} />
	<link rel="canonical" href={canonical} />
	<meta property="og:title" content={title} />
	<meta property="og:description" content={description} />
	<meta property="og:type" content={ogType} />
	<meta property="og:site_name" content="Noura" />
	<meta property="og:url" content={canonical} />
	<meta property="og:locale" content={ogLocale} />
	<meta property="og:locale:alternate" content={ogLocaleAlternate} />
	<meta property="og:image" content={ogImage} />
	<meta property="og:image:width" content="1200" />
	<meta property="og:image:height" content="630" />
	<meta property="og:image:alt" content={resolvedAlt} />
	<meta name="twitter:card" content="summary_large_image" />
	<meta name="twitter:title" content={title} />
	<meta name="twitter:description" content={description} />
	<meta name="twitter:image" content={ogImage} />
	<meta name="twitter:image:alt" content={resolvedAlt} />
	{#if jsonLdHtml}
		<!-- eslint-disable-next-line svelte/no-at-html-tags -->
		{@html jsonLdHtml}
	{/if}
</svelte:head>
