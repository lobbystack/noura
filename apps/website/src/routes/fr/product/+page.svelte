<script lang="ts">
	import { resolve } from '$app/paths';
	import ProductPage from '$lib/components/ProductPage.svelte';
	import { productCopy } from '$lib/product-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<ProductPage
	locale="fr"
	copy={productCopy.fr}
	canonical={`${siteConfig.marketingUrl}fr/product/`}
	links={{
		download: resolve('/fr/#download'),
		pricing: resolve('/fr/pricing/'),
		solutions: resolve('/fr/solutions/'),
	}}
/>
