<script lang="ts">
	import { resolve } from '$app/paths';
	import BlogPostPage from '$lib/components/BlogPostPage.svelte';
	import { siteConfig } from '$lib/site-config';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<BlogPostPage
	locale="es"
	post={data.post}
	canonical={`${siteConfig.marketingUrl}es/blog/${data.post.slug}/`}
	links={{
		blog: resolve('/es/blog/'),
		download: resolve('/es/#download'),
		pricing: resolve('/es/pricing/'),
		product: resolve('/es/product/'),
	}}
/>
