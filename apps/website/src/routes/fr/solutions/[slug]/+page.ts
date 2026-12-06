import { error } from '@sveltejs/kit';
import {
	solutionPages,
	solutionSlugs,
	type SolutionSlug,
} from '$lib/solution-pages';
import type { EntryGenerator, PageLoad } from './$types';

export const entries: EntryGenerator = () =>
	solutionSlugs.map((slug) => ({ slug }));

export const load: PageLoad = ({ params }) => {
	if (!solutionSlugs.includes(params.slug as SolutionSlug)) {
		error(404, 'Not found');
	}
	const slug = params.slug as SolutionSlug;
	return { pageData: solutionPages[slug].fr };
};
