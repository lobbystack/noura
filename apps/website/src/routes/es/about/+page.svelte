<script lang="ts">
	import { resolve } from '$app/paths';
	import AboutPage from '$lib/components/AboutPage.svelte';
	import { aboutCopy } from '$lib/about-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<AboutPage
	locale="es"
	copy={aboutCopy.es}
	canonical={`${siteConfig.marketingUrl}es/about/`}
	links={{
		download: resolve('/es/#download'),
		product: resolve('/es/product/'),
	}}
/>
