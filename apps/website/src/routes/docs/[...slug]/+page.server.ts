import { error } from '@sveltejs/kit';
import { getNonIndexDocSlugs, getRenderedDoc } from '$lib/server/docs';
import type { EntryGenerator, PageServerLoad } from './$types';

export const entries: EntryGenerator = () =>
	getNonIndexDocSlugs().map((slug) => ({ slug }));

export const load: PageServerLoad = async ({ params }) => {
	const slug = params.slug.replace(/^\/+|\/+$/g, '');
	const doc = await getRenderedDoc(slug);
	if (!doc) {
		error(404, 'Documentation page not found');
	}
	return { doc };
};
