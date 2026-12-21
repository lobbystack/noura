<script lang="ts">
	import { resolve } from '$app/paths';
	import SolutionDetailPage from '$lib/components/SolutionDetailPage.svelte';
	import { siteConfig } from '$lib/site-config';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<SolutionDetailPage
	locale="es"
	pageData={data.pageData}
	canonical={`${siteConfig.marketingUrl}es/solutions/${data.pageData.slug}/`}
	links={{
		download: resolve('/es/#download'),
		pricing: resolve('/es/pricing/'),
		product: resolve('/es/product/'),
		solutions: resolve('/es/solutions/'),
	}}
/>
