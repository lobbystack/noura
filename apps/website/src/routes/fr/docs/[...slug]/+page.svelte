<script lang="ts">
	import SeoHead from '$lib/components/SeoHead.svelte';
	import { breadcrumbSchema, organizationSchema } from '$lib/seo';
	import { siteConfig } from '$lib/site-config';
	import FrDocsArticle from '../FrDocsArticle.svelte';
	import FrDocsToc from '../FrDocsToc.svelte';

	let { data } = $props();

	const title = $derived(`${data.doc.title} · Documentation de Noura`);
	const description = $derived(
		data.doc.description ||
			`Documentation sur ${data.doc.title} dans Noura.`,
	);
	const canonical = $derived(
		new URL(data.doc.href, siteConfig.marketingUrl).href,
	);
	const enCanonical = $derived(
		new URL(`/docs/${data.doc.slug}/`, siteConfig.marketingUrl).href,
	);
	const esCanonical = $derived(
		new URL(`/es/docs/${data.doc.slug}/`, siteConfig.marketingUrl).href,
	);
	const schemas = $derived([
		organizationSchema(),
		breadcrumbSchema([
			{ name: 'Noura', url: `${siteConfig.marketingUrl}fr/` },
			...data.doc.breadcrumbs.map((crumb) => ({
				name: crumb.label,
				url: new URL(crumb.href, siteConfig.marketingUrl).href,
			})),
			{ name: data.doc.title, url: canonical },
		]),
	]);
</script>

<SeoHead
	locale="fr"
	{title}
	{description}
	{canonical}
	ogType="article"
	{schemas}
/>

<svelte:head>
	<link rel="alternate" hreflang="en" href={enCanonical} />
	<link rel="alternate" hreflang="fr-CA" href={canonical} />
	<link rel="alternate" hreflang="es" href={esCanonical} />
	<link rel="alternate" hreflang="x-default" href={enCanonical} />
</svelte:head>

<main id="main" class="min-w-0 flex-1">
	<FrDocsArticle doc={data.doc} />
</main>

<FrDocsToc
	headings={data.doc.headings}
	githubEditUrl={data.doc.githubEditUrl}
	rawMarkdown={data.doc.rawMarkdown}
/>
