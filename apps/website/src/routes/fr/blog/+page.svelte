<script lang="ts">
	import { resolve } from '$app/paths';
	import BlogIndexPage from '$lib/components/BlogIndexPage.svelte';
	import { blogPosts, blogSlugs } from '$lib/blog-posts';
	import { siteConfig } from '$lib/site-config';

	const posts = blogSlugs.map((slug) => blogPosts[slug].fr);
</script>

<BlogIndexPage
	locale="fr"
	canonical={`${siteConfig.marketingUrl}fr/blog/`}
	{posts}
	links={{
		download: resolve('/fr/#download'),
		pricing: resolve('/fr/pricing/'),
		postHref: (slug) => resolve(`/fr/blog/${slug}/` as `/fr/blog/${string}/`),
	}}
/>
