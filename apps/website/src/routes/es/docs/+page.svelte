<script lang="ts">
	import SeoHead from '$lib/components/SeoHead.svelte';
	import { breadcrumbSchema, organizationSchema } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';
	import EsDocsLanding from './EsDocsLanding.svelte';

	let { data } = $props();

	const title = $derived(
		data.doc?.title
			? `${data.doc.title} · Noura`
			: 'Documentación de Noura · Noura',
	);
	const description = $derived(
		data.doc?.description ||
			'Guías para usar Noura, autoalojar la sincronización cifrada y crear plugins WebAssembly.',
	);
	const enCanonical = `${siteConfig.marketingUrl}docs/`;
	const frCanonical = `${siteConfig.marketingUrl}fr/docs/`;
	const canonical = `${siteConfig.marketingUrl}es/docs/`;
	const schemas = $derived([
		organizationSchema(),
		breadcrumbSchema([
			{ name: 'Noura', url: `${siteConfig.marketingUrl}es/` },
			{ name: 'Documentación', url: canonical },
		]),
	]);
</script>

<SeoHead locale="es" {title} {description} {canonical} {schemas} />

<svelte:head>
	<link rel="alternate" hreflang="en" href={enCanonical} />
	<link rel="alternate" hreflang="fr-CA" href={frCanonical} />
	<link rel="alternate" hreflang="es" href={canonical} />
	<link rel="alternate" hreflang="x-default" href={enCanonical} />
</svelte:head>

<main id="main" class="min-w-0 flex-1">
	<EsDocsLanding />
</main>
