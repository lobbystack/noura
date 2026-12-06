import { error } from '@sveltejs/kit';
import {
	productPages,
	productSlugs,
	type ProductSlug,
} from '$lib/product-pages';
import type { EntryGenerator, PageLoad } from './$types';

export const entries: EntryGenerator = () =>
	productSlugs.map((slug) => ({ slug }));

export const load: PageLoad = ({ params }) => {
	if (!productSlugs.includes(params.slug as ProductSlug)) {
		error(404, 'Not found');
	}
	const slug = params.slug as ProductSlug;
	return { pageData: productPages[slug].fr };
};
