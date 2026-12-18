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
	const schemas = $derived([
		organizationSchema(),
		breadcrumbSchema([
			{ name: 'Noura', url: siteConfig.marketingUrl },
			{ name: 'Docs', url: canonical },
		]),
	]);
</script>

<SeoHead {title} {description} {canonical} {schemas} />

<main id="main" class="min-w-0 flex-1">
	<DocsLanding
		doc={data.doc}
		tabs={data.tabs}
		popularGuides={data.popularGuides}
	/>
</main>
