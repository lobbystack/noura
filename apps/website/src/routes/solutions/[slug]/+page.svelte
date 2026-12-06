<script lang="ts">
	import { resolve } from '$app/paths';
	import SolutionDetailPage from '$lib/components/SolutionDetailPage.svelte';
	import { siteConfig } from '$lib/site-config';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<SolutionDetailPage
	locale="en"
	pageData={data.pageData}
	canonical={`${siteConfig.marketingUrl}solutions/${data.pageData.slug}/`}
	links={{
		download: resolve('/#download'),
		pricing: resolve('/pricing/'),
		product: resolve('/product/'),
		solutions: resolve('/solutions/'),
	}}
/>
