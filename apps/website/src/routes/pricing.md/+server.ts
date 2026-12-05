import { pricingMarkdown } from '$lib/server/markdown';
import type { RequestHandler } from './$types';

export const prerender = true;
export const trailingSlash = 'never';

export const GET: RequestHandler = () =>
	new Response(pricingMarkdown(), {
		headers: { 'content-type': 'text/markdown; charset=utf-8' },
	});
