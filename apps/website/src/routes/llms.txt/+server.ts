import { getAllDocs } from '$lib/server/docs';
import { llmsText } from '$lib/server/markdown';
import { latestRelease } from '$lib/server/release';
import type { RequestHandler } from './$types';

export const prerender = true;
export const trailingSlash = 'never';

export const GET: RequestHandler = async () =>
	new Response(llmsText(await latestRelease(), getAllDocs()), {
		headers: { 'content-type': 'text/plain; charset=utf-8' },
	});
