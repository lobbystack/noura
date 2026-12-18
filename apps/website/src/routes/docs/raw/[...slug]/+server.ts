import { error } from '@sveltejs/kit';
import { getRawDocSlugs, getRawMarkdownBySlug } from '$lib/server/docs';
import type { EntryGenerator, RequestHandler } from './$types';

export const prerender = true;
export const trailingSlash = 'never';

export const entries: EntryGenerator = () =>
	getRawDocSlugs().map((slug) => ({ slug }));

export const GET: RequestHandler = ({ params }) => {
	const cleaned = params.slug.replace(/^\/+|\/+$/g, '');
	const withoutExt = cleaned.endsWith('.txt')
		? cleaned.slice(0, -'.txt'.length)
		: cleaned;
	const slug = withoutExt === 'index' ? '' : withoutExt;
	const raw = getRawMarkdownBySlug(slug);
	if (raw === null) {
		error(404, 'Not found');
	}
	return new Response(raw, {
		headers: {
			'content-type': 'text/plain; charset=utf-8',
		},
	});
};
