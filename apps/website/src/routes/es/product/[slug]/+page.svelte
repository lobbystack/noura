<script lang="ts">
	import { resolve } from '$app/paths';
	import ProductDetailPage from '$lib/components/ProductDetailPage.svelte';
	import { siteConfig } from '$lib/site-config';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<ProductDetailPage
	locale="es"
	pageData={data.pageData}
	canonical={`${siteConfig.marketingUrl}es/product/${data.pageData.slug}/`}
	links={{
		download: resolve('/es/#download'),
		pricing: resolve('/es/pricing/'),
		product: resolve('/es/product/'),
		solutions: resolve('/es/solutions/'),
	}}
/>
