import { getSearchIndex } from '$lib/server/docs';
import type { RequestHandler } from './$types';

export const prerender = true;
export const trailingSlash = 'never';

export const GET: RequestHandler = async () => {
	const index = await getSearchIndex('fr');
	return new Response(JSON.stringify(index), {
		headers: {
			'content-type': 'application/json; charset=utf-8',
		},
	});
};
