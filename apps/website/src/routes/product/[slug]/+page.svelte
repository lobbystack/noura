<script lang="ts">
	import { resolve } from '$app/paths';
	import ProductDetailPage from '$lib/components/ProductDetailPage.svelte';
	import { siteConfig } from '$lib/site-config';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<ProductDetailPage
	locale="en"
	pageData={data.pageData}
	canonical={`${siteConfig.marketingUrl}product/${data.pageData.slug}/`}
	links={{
		download: resolve('/#download'),
		pricing: resolve('/pricing/'),
		product: resolve('/product/'),
		solutions: resolve('/solutions/'),
	}}
/>
