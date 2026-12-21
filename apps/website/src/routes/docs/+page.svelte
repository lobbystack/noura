<script lang="ts">
	import SeoHead from '$lib/components/SeoHead.svelte';
	import DocsLanding from '$lib/components/docs/DocsLanding.svelte';
	import { breadcrumbSchema, organizationSchema } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';

	let { data } = $props();

	const title = $derived(
		data.doc?.title
			? `${data.doc.title} · Noura`
			: 'Noura Documentation · Noura',
	);
	const description = $derived(
		data.doc?.description ||
			'Guides for using Noura, self-hosting encrypted sync, and building WebAssembly plugins.',
	);
	const canonical = `${siteConfig.marketingUrl}docs/`;
	const frCanonical = `${siteConfig.marketingUrl}fr/docs/`;
	const esCanonical = `${siteConfig.marketingUrl}es/docs/`;
	const schemas = $derived([
		organizationSchema(),
		breadcrumbSchema([
			{ name: 'Noura', url: siteConfig.marketingUrl },
			{ name: 'Docs', url: canonical },
		]),
	]);
</script>

<SeoHead {title} {description} {canonical} {schemas} />

<svelte:head>
	<link rel="alternate" hreflang="en" href={canonical} />
	<link rel="alternate" hreflang="fr-CA" href={frCanonical} />
	<link rel="alternate" hreflang="es" href={esCanonical} />
	<link rel="alternate" hreflang="x-default" href={canonical} />
</svelte:head>

<main id="main" class="min-w-0 flex-1">
	<DocsLanding />
</main>
