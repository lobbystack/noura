<script lang="ts">
	import { resolve } from '$app/paths';
	import BlogIndexPage from '$lib/components/BlogIndexPage.svelte';
	import { blogPosts, blogSlugs } from '$lib/blog-posts';
	import { siteConfig } from '$lib/site-config';

	const posts = blogSlugs.map((slug) => blogPosts[slug].es);
</script>

<BlogIndexPage
	locale="es"
	canonical={`${siteConfig.marketingUrl}es/blog/`}
	{posts}
	links={{
		download: resolve('/es/#download'),
		pricing: resolve('/es/pricing/'),
		postHref: (slug) => resolve(`/es/blog/${slug}/` as `/es/blog/${string}/`),
	}}
/>
