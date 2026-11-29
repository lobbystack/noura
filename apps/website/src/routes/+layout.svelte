<script lang="ts">
	import { asset } from '$app/paths';
	import { page } from '$app/state';
	import { alternates, langTag } from '$lib/i18n';
	import { siteConfig } from '$lib/site-config';
	import './global.css';
	import CookieBanner from '$lib/components/CookieBanner.svelte';
	import SiteFooter from '$lib/components/SiteFooter.svelte';
	import SiteHeader from '$lib/components/SiteHeader.svelte';

	let { children } = $props();

	const versions = $derived(alternates(page.url.pathname));
	const absolute = (path: string) =>
		new URL(path, siteConfig.marketingUrl).href;
</script>

<svelte:head>
	<link rel="icon" href={asset('/favicon.png')} type="image/png" />
	<link rel="apple-touch-icon" href={asset('/apple-touch-icon.png')} />
	{#if versions}
		<link rel="alternate" hreflang={langTag.en} href={absolute(versions.en)} />
		<link rel="alternate" hreflang={langTag.fr} href={absolute(versions.fr)} />
		<link rel="alternate" hreflang="x-default" href={absolute(versions.en)} />
	{/if}
</svelte:head>

<SiteHeader />
{@render children()}
<SiteFooter />
<CookieBanner />
