import { error } from '@sveltejs/kit';
import { blogPosts, blogSlugs, type BlogSlug } from '$lib/blog-posts';
import type { EntryGenerator, PageLoad } from './$types';

export const entries: EntryGenerator = () =>
	blogSlugs.map((slug) => ({ slug }));

export const load: PageLoad = ({ params }) => {
	if (!blogSlugs.includes(params.slug as BlogSlug)) {
		error(404, 'Not found');
	}
	const slug = params.slug as BlogSlug;
	return { post: blogPosts[slug].en };
};
