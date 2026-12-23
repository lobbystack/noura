<script lang="ts">
	import { resolve } from '$app/paths';
	import SolutionDetailPage from '$lib/components/SolutionDetailPage.svelte';
	import { siteConfig } from '$lib/site-config';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<SolutionDetailPage
	locale="fr"
	pageData={data.pageData}
	canonical={`${siteConfig.marketingUrl}fr/solutions/${data.pageData.slug}/`}
	links={{
		download: resolve('/fr/#download'),
		pricing: resolve('/fr/pricing/'),
		product: resolve('/fr/product/'),
		solutions: resolve('/fr/solutions/'),
	}}
/>
