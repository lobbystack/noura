<script lang="ts">
	import SeoHead from '$lib/components/SeoHead.svelte';
	import { breadcrumbSchema, organizationSchema } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';
	import EsDocsArticle from '../EsDocsArticle.svelte';
	import EsDocsToc from '../EsDocsToc.svelte';

	let { data } = $props();

	const title = $derived(`${data.doc.title} · Documentación de Noura`);
	const description = $derived(
		data.doc.description ||
			`Documentación sobre ${data.doc.title} en Noura.`,
	);
	const canonical = $derived(
		new URL(data.doc.href, siteConfig.marketingUrl).href,
	);
	const enCanonical = $derived(
		new URL(`/docs/${data.doc.slug}/`, siteConfig.marketingUrl).href,
	);
	const frCanonical = $derived(
		new URL(`/fr/docs/${data.doc.slug}/`, siteConfig.marketingUrl).href,
	);
	const schemas = $derived([
		organizationSchema(),
		breadcrumbSchema([
			{ name: 'Noura', url: `${siteConfig.marketingUrl}es/` },
			...data.doc.breadcrumbs.map((crumb) => ({
				name: crumb.label,
				url: new URL(crumb.href, siteConfig.marketingUrl).href,
			})),
			{ name: data.doc.title, url: canonical },
		]),
	]);
</script>

<SeoHead
	locale="es"
	{title}
	{description}
	{canonical}
	ogType="article"
	{schemas}
/>

<svelte:head>
	<link rel="alternate" hreflang="en" href={enCanonical} />
	<link rel="alternate" hreflang="fr-CA" href={frCanonical} />
	<link rel="alternate" hreflang="es" href={canonical} />
	<link rel="alternate" hreflang="x-default" href={enCanonical} />
</svelte:head>

<main id="main" class="min-w-0 flex-1">
	<EsDocsArticle doc={data.doc} />
</main>

<EsDocsToc
	headings={data.doc.headings}
	githubEditUrl={data.doc.githubEditUrl}
	rawMarkdown={data.doc.rawMarkdown}
/>
