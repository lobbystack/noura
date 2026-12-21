import { getPopularGuides, getRenderedDoc } from '$lib/server/docs';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async () => ({
	doc: await getRenderedDoc('', 'fr'),
	popularGuides: getPopularGuides('fr'),
});
