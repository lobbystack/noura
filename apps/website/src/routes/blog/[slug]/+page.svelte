<script lang="ts">
	import { resolve } from '$app/paths';
	import BlogPostPage from '$lib/components/BlogPostPage.svelte';
	import { siteConfig } from '$lib/site-config';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<BlogPostPage
	locale="en"
	post={data.post}
	canonical={`${siteConfig.marketingUrl}blog/${data.post.slug}/`}
	links={{
		blog: resolve('/blog/'),
		download: resolve('/#download'),
		pricing: resolve('/pricing/'),
		product: resolve('/product/'),
	}}
/>
