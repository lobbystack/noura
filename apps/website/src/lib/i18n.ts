/**
 * The site is in English, with French and Spanish versions of the product,
 * solutions, pricing, blog, about, and legal pages. Translated pages live under
 * `/fr/` and `/es/` at the same path as their English page.
 */
import { blogSlugs } from '$lib/blog-posts';
import { productSlugs } from '$lib/product-pages';
import { solutionSlugs } from '$lib/solution-pages';

export type Locale = 'en' | 'fr' | 'es';

export const locales: ReadonlyArray<Locale> = ['en', 'fr', 'es'];

/** The `lang` and `hreflang` value for each locale. */
export const langTag: Record<Locale, string> = {
	en: 'en',
	fr: 'fr-CA',
	es: 'es',
};

export const localePrefix: Record<Locale, string> = {
	en: '',
	fr: '/fr',
	es: '/es',
};

export const localeLabel: Record<Locale, string> = {
	en: 'English',
	fr: 'Français',
	es: 'Español',
};

export const localeShortLabel: Record<Locale, string> = {
	en: 'EN',
	fr: 'FR',
	es: 'ES',
};

/** English paths that have French and Spanish versions under `/fr` and `/es`. */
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

export const localeFromPath = (path: string): Locale => {
	if (path === '/fr' || path.startsWith('/fr/')) return 'fr';
	if (path === '/es' || path.startsWith('/es/')) return 'es';
	return 'en';
};

/** Every language version of a page, or null when it exists only in English. */
export function alternates(path: string): Record<Locale, string> | null {
	const locale = localeFromPath(path);
	const english =
		locale === 'en' ? path : path.slice(localePrefix[locale].length) || '/';
	return translatedPaths.includes(english)
		? { en: english, fr: `/fr${english}`, es: `/es${english}` }
		: null;
}
