<script lang="ts">
	import { afterNavigate } from '$app/navigation';
	import { asset } from '$app/paths';
	import { page } from '$app/state';
	import { trackPageview } from '$lib/analytics';
	import { isDocsPath } from '$lib/docs-types';
	import { alternates, langTag } from '$lib/i18n';
	import { siteConfig } from '$lib/site-config';
	import './global.css';
	import SiteFooter from '$lib/components/SiteFooter.svelte';
	import SiteHeader from '$lib/components/SiteHeader.svelte';

	let { children } = $props();

	const onDocs = $derived(isDocsPath(page.url.pathname));
	const versions = $derived(alternates(page.url.pathname));
	const absolute = (path: string) =>
		new URL(path, siteConfig.marketingUrl).href;

	let lastTracked = '';
	afterNavigate(({ to }) => {
		if (!to) return;
		if (!isDocsPath(to.url.pathname)) {
			document.documentElement.classList.remove('dark');
		}
		const key = `${to.url.pathname}${to.url.search}`;
		if (key === lastTracked) return;
		lastTracked = key;
		trackPageview(to.url);
	});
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

{#if !onDocs}
	<SiteHeader />
{/if}
{@render children()}
{#if !onDocs}
	<SiteFooter />
{/if}
