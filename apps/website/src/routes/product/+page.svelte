<script lang="ts">
	import { resolve } from '$app/paths';
	import ProductPage from '$lib/components/ProductPage.svelte';
	import { productCopy } from '$lib/product-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<ProductPage
	locale="en"
	copy={productCopy.en}
	canonical={`${siteConfig.marketingUrl}product/`}
	links={{
		download: resolve('/#download'),
		pricing: resolve('/pricing/'),
		solutions: resolve('/solutions/'),
	}}
/>
