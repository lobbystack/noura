<script lang="ts">
	import { resolve } from '$app/paths';
	import ProductDetailPage from '$lib/components/ProductDetailPage.svelte';
	import { siteConfig } from '$lib/site-config';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<ProductDetailPage
	locale="fr"
	pageData={data.pageData}
	canonical={`${siteConfig.marketingUrl}fr/product/${data.pageData.slug}/`}
	links={{
		download: resolve('/fr/#download'),
		pricing: resolve('/fr/pricing/'),
		product: resolve('/fr/product/'),
		solutions: resolve('/fr/solutions/'),
	}}
/>
