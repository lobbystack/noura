<script lang="ts">
	import { resolve } from '$app/paths';
	import SolutionsPage from '$lib/components/SolutionsPage.svelte';
	import { solutionsCopy } from '$lib/solutions-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<SolutionsPage
	locale="en"
	copy={solutionsCopy.en}
	canonical={`${siteConfig.marketingUrl}solutions/`}
	links={{
		download: resolve('/#download'),
		pricing: resolve('/pricing/'),
		product: resolve('/product/'),
	}}
/>
