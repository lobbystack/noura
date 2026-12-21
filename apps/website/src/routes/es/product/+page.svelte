<script lang="ts">
	import { resolve } from '$app/paths';
	import ProductPage from '$lib/components/ProductPage.svelte';
	import { productCopy } from '$lib/product-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<ProductPage
	locale="es"
	copy={productCopy.es}
	canonical={`${siteConfig.marketingUrl}es/product/`}
	links={{
		download: resolve('/es/#download'),
		pricing: resolve('/es/pricing/'),
		solutions: resolve('/es/solutions/'),
	}}
/>
