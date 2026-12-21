<script lang="ts">
	import { resolve } from '$app/paths';
	import SolutionsPage from '$lib/components/SolutionsPage.svelte';
	import { solutionsCopy } from '$lib/solutions-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<SolutionsPage
	locale="es"
	copy={solutionsCopy.es}
	canonical={`${siteConfig.marketingUrl}es/solutions/`}
	links={{
		download: resolve('/es/#download'),
		pricing: resolve('/es/pricing/'),
		product: resolve('/es/product/'),
	}}
/>
