<script lang="ts">
	import { resolve } from '$app/paths';
	import BlogPostPage from '$lib/components/BlogPostPage.svelte';
	import { siteConfig } from '$lib/site-config';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<BlogPostPage
	locale="fr"
	post={data.post}
	canonical={`${siteConfig.marketingUrl}fr/blog/${data.post.slug}/`}
	links={{
		blog: resolve('/fr/blog/'),
		download: resolve('/fr/#download'),
		pricing: resolve('/fr/pricing/'),
		product: resolve('/fr/product/'),
	}}
/>
