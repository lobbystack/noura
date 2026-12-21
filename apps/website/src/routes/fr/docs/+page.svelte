<script lang="ts">
	import SeoHead from '$lib/components/SeoHead.svelte';
	import { breadcrumbSchema, organizationSchema } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';
	import FrDocsLanding from './FrDocsLanding.svelte';

	let { data } = $props();

	const title = $derived(
		data.doc?.title
			? `${data.doc.title} · Noura`
			: 'Documentation de Noura · Noura',
	);
	const description = $derived(
		data.doc?.description ||
			'Guides pour utiliser Noura, auto-héberger la synchronisation chiffrée et créer des extensions WebAssembly.',
	);
	const enCanonical = `${siteConfig.marketingUrl}docs/`;
	const canonical = `${siteConfig.marketingUrl}fr/docs/`;
	const esCanonical = `${siteConfig.marketingUrl}es/docs/`;
	const schemas = $derived([
		organizationSchema(),
		breadcrumbSchema([
			{ name: 'Noura', url: `${siteConfig.marketingUrl}fr/` },
			{ name: 'Documentation', url: canonical },
		]),
	]);
</script>

<SeoHead locale="fr" {title} {description} {canonical} {schemas} />

<svelte:head>
	<link rel="alternate" hreflang="en" href={enCanonical} />
	<link rel="alternate" hreflang="fr-CA" href={canonical} />
	<link rel="alternate" hreflang="es" href={esCanonical} />
	<link rel="alternate" hreflang="x-default" href={enCanonical} />
</svelte:head>

<main id="main" class="min-w-0 flex-1">
	<FrDocsLanding />
</main>
