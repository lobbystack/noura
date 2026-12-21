import { error } from '@sveltejs/kit';
import { getNonIndexDocSlugs, getRenderedDoc } from '$lib/server/docs';
import type { EntryGenerator, PageServerLoad } from './$types';

export const entries: EntryGenerator = () =>
	getNonIndexDocSlugs('fr').map((slug) => ({ slug }));

export const load: PageServerLoad = async ({ params }) => {
	const slug = params.slug.replace(/^\/+|\/+$/g, '');
	const doc = await getRenderedDoc(slug, 'fr');
	if (!doc) {
		error(404, 'Page de documentation introuvable');
	}
	return { doc };
};
