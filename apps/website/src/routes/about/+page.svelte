<script lang="ts">
	import { resolve } from '$app/paths';
	import AboutPage from '$lib/components/AboutPage.svelte';
	import { aboutCopy } from '$lib/about-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<AboutPage
	locale="en"
	copy={aboutCopy.en}
	canonical={`${siteConfig.marketingUrl}about/`}
	links={{
		download: resolve('/#download'),
		product: resolve('/product/'),
	}}
/>
