<script lang="ts">
	import { resolve } from '$app/paths';
	import BlogIndexPage from '$lib/components/BlogIndexPage.svelte';
	import { blogPosts, blogSlugs } from '$lib/blog-posts';
	import { siteConfig } from '$lib/site-config';

	const posts = blogSlugs.map((slug) => blogPosts[slug].en);
</script>

<BlogIndexPage
	locale="en"
	canonical={`${siteConfig.marketingUrl}blog/`}
	{posts}
	links={{
		download: resolve('/#download'),
		pricing: resolve('/pricing/'),
		postHref: (slug) => resolve(`/blog/${slug}/` as `/blog/${string}/`),
	}}
/>
