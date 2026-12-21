<script lang="ts">
	import { resolve } from '$app/paths';
	import PricingPage from '$lib/components/PricingPage.svelte';
	import { pricingCopy } from '$lib/pricing-copy';
	import { siteConfig } from '$lib/site-config';
</script>

<PricingPage
	locale="es"
	copy={pricingCopy.es}
	canonical={`${siteConfig.marketingUrl}es/pricing/`}
	links={{
		terms: resolve('/es/terms/#subscriptions'),
		refunds: resolve('/es/terms/#refunds'),
		privacy: resolve('/es/privacy/'),
		download: resolve('/es/#download'),
	}}
/>
