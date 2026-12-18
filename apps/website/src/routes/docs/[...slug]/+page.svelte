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

<main id="main" class="min-w-0 flex-1">
	<DocsArticle doc={data.doc} />
</main>

<DocsToc
	headings={data.doc.headings}
	githubEditUrl={data.doc.githubEditUrl}
	rawMarkdown={data.doc.rawMarkdown}
/>
