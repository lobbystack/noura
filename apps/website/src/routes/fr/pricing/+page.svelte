<script lang="ts">
	import { resolve } from '$app/paths';
	import PricingPage from '$lib/components/PricingPage.svelte';
	import { pricingCopy } from '$lib/pricing-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<PricingPage
	locale="fr"
	copy={pricingCopy.fr}
	canonical={`${siteConfig.marketingUrl}fr/pricing/`}
	links={{
		terms: resolve('/fr/terms/#subscriptions'),
		refunds: resolve('/fr/terms/#refunds'),
		privacy: resolve('/fr/privacy/'),
		download: resolve('/fr/#download'),
	}}
/>
