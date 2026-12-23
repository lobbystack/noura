<script lang="ts">
	import { resolve } from '$app/paths';
	import SolutionsPage from '$lib/components/SolutionsPage.svelte';
	import { solutionsCopy } from '$lib/solutions-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<SolutionsPage
	locale="fr"
	copy={solutionsCopy.fr}
	canonical={`${siteConfig.marketingUrl}fr/solutions/`}
	links={{
		download: resolve('/fr/#download'),
		pricing: resolve('/fr/pricing/'),
		product: resolve('/fr/product/'),
	}}
/>
