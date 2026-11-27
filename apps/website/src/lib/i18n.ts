/**
 * The site is in English, with French versions of the pages a Québec customer
 * needs before buying: pricing, terms, privacy and cookies. French pages live
 * under `/fr/` at the same path as their English page.
 */
export type Locale = 'en' | 'fr';

/** The `lang` and `hreflang` value for each locale. */
export const langTag: Record<Locale, string> = { en: 'en', fr: 'fr-CA' };

/** English paths that have a French version under `/fr`. */
const translated = ['/pricing/', '/terms/', '/privacy/', '/cookies/'];

export const localeFromPath = (path: string): Locale =>
	path === '/fr' || path.startsWith('/fr/') ? 'fr' : 'en';

/** Both language versions of a page, or null when it exists only in English. */
export function alternates(path: string): Record<Locale, string> | null {
	const english = localeFromPath(path) === 'fr' ? path.slice(3) : path;
	return translated.includes(english)
		? { en: english, fr: `/fr${english}` }
		: null;
}
