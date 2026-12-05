import { alternates } from '$lib/i18n';
import { latestRelease } from '$lib/server/release';
import { siteConfig } from '$lib/site-config';
import type { RequestHandler } from './$types';

export const prerender = true;
export const trailingSlash = 'never';

/** A page's path, and the date its content last changed when the site knows it. */
type Page = [string, string?];

async function pages(): Promise<ReadonlyArray<Page>> {
	const release = await latestRelease();
	const policies = siteConfig.legal.effectiveDate;
	const english: ReadonlyArray<Page> = [
		['/', release?.date],
		['/pricing/', policies],
		['/privacy/', policies],
		['/terms/', policies],
		['/cookies/', policies],
	];
	return english.flatMap(([path, date]) => {
		const versions = alternates(path);
		const found: Page[] = versions
			? [
					[versions.en, date],
					[versions.fr, date],
				]
			: [[path, date]];
		return found;
	});
}

export const GET: RequestHandler = async () => {
	const urls = (await pages()).map(([path, date]) => {
		const loc = new URL(path, siteConfig.marketingUrl).href;
		const lastmod = date ? `<lastmod>${date}</lastmod>` : '';
		return `\t<url><loc>${loc}</loc>${lastmod}</url>`;
	});
	const xml = [
		'<?xml version="1.0" encoding="UTF-8"?>',
		'<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
		...urls,
		'</urlset>',
		'',
	].join('\n');
	return new Response(xml, {
		headers: { 'content-type': 'application/xml; charset=utf-8' },
	});
};
