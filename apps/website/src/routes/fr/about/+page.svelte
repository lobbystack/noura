<script lang="ts">
	import { resolve } from '$app/paths';
	import AboutPage from '$lib/components/AboutPage.svelte';
	import { aboutCopy } from '$lib/about-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<AboutPage
	locale="fr"
	copy={aboutCopy.fr}
	canonical={`${siteConfig.marketingUrl}fr/about/`}
	links={{
		download: resolve('/fr/#download'),
		product: resolve('/fr/product/'),
	}}
/>
