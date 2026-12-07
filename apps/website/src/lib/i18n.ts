/**
 * The site is in English, with French versions of the product, solutions,
 * pricing, and legal pages. French pages live under `/fr/` at the same path
 * as their English page.
 */
import { blogSlugs } from '$lib/blog-posts';
import { productSlugs } from '$lib/product-pages';
import { solutionSlugs } from '$lib/solution-pages';

export type Locale = 'en' | 'fr';

/** The `lang` and `hreflang` value for each locale. */
export const langTag: Record<Locale, string> = { en: 'en', fr: 'fr-CA' };

/** English paths that have a French version under `/fr`. */
export const translatedPaths: ReadonlyArray<string> = [
	'/',
	'/about/',
	'/blog/',
	'/product/',
	'/solutions/',
	'/pricing/',
	'/terms/',
	'/privacy/',
	'/cookies/',
	...blogSlugs.map((slug) => `/blog/${slug}/`),
	...productSlugs.map((slug) => `/product/${slug}/`),
	...solutionSlugs.map((slug) => `/solutions/${slug}/`),
];

export const localeFromPath = (path: string): Locale =>
	path === '/fr' || path.startsWith('/fr/') ? 'fr' : 'en';

/** Both language versions of a page, or null when it exists only in English. */
export function alternates(path: string): Record<Locale, string> | null {
	const english = localeFromPath(path) === 'fr' ? path.slice(3) : path;
	return translatedPaths.includes(english)
		? { en: english, fr: `/fr${english}` }
		: null;
}
