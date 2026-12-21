<script lang="ts">
	import SeoHead from '$lib/components/SeoHead.svelte';
	import DocsArticle from '$lib/components/docs/DocsArticle.svelte';
	import DocsToc from '$lib/components/docs/DocsToc.svelte';
	import { breadcrumbSchema, organizationSchema } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';

	let { data } = $props();

	const title = $derived(`${data.doc.title} · Noura Docs`);
	const description = $derived(
		data.doc.description || `Documentation for ${data.doc.title} in Noura.`,
	);
	const canonical = $derived(
		new URL(data.doc.href, siteConfig.marketingUrl).href,
	);
	const frCanonical = $derived(
		new URL(`/fr/docs/${data.doc.slug}/`, siteConfig.marketingUrl).href,
	);
	const esCanonical = $derived(
		new URL(`/es/docs/${data.doc.slug}/`, siteConfig.marketingUrl).href,
	);
	const schemas = $derived([
		organizationSchema(),
		breadcrumbSchema([
			{ name: 'Noura', url: siteConfig.marketingUrl },
			...data.doc.breadcrumbs.map((crumb) => ({
				name: crumb.label,
				url: new URL(crumb.href, siteConfig.marketingUrl).href,
			})),
			{ name: data.doc.title, url: canonical },
		]),
	]);
</script>

<SeoHead {title} {description} {canonical} ogType="article" {schemas} />

<svelte:head>
	<link rel="alternate" hreflang="en" href={canonical} />
	<link rel="alternate" hreflang="fr-CA" href={frCanonical} />
	<link rel="alternate" hreflang="es" href={esCanonical} />
	<link rel="alternate" hreflang="x-default" href={canonical} />
</svelte:head>

<main id="main" class="min-w-0 flex-1">
	<DocsArticle doc={data.doc} />
</main>

<DocsToc
	headings={data.doc.headings}
	githubEditUrl={data.doc.githubEditUrl}
	rawMarkdown={data.doc.rawMarkdown}
/>
