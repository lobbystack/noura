<script lang="ts">
	import { locales, type Locale } from '$lib/i18n';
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

	const defaultAlt: Record<Locale, string> = {
		en: 'The Noura desktop app with a Markdown note open beside workspace folders',
		fr: 'L’application Noura affichant une note Markdown ouverte dans l’éditeur à côté des dossiers de l’espace',
		es: 'La aplicación de escritorio Noura con una nota en Markdown abierta junto a las carpetas del espacio de trabajo',
	};

	const ogLocaleMap: Record<Locale, string> = {
		en: 'en_US',
		fr: 'fr_CA',
		es: 'es_ES',
	};

	const resolvedAlt = $derived(ogImageAlt ?? defaultAlt[locale]);

	const ogLocale = $derived(ogLocaleMap[locale]);
	const ogLocaleAlternates = $derived(
		locales.filter((l) => l !== locale).map((l) => ogLocaleMap[l]),
	);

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
	{#each ogLocaleAlternates as altLocale (altLocale)}
		<meta property="og:locale:alternate" content={altLocale} />
	{/each}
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
