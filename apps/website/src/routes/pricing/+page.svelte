<script lang="ts">
	import { resolve } from '$app/paths';
	import PricingPage from '$lib/components/PricingPage.svelte';
	import { pricingCopy } from '$lib/pricing-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<PricingPage
	locale="en"
	copy={pricingCopy.en}
	canonical={`${siteConfig.marketingUrl}pricing/`}
	links={{
		terms: resolve('/terms/#subscriptions'),
		refunds: resolve('/terms/#refunds'),
		privacy: resolve('/privacy/'),
		download: resolve('/#download'),
	}}
/>
