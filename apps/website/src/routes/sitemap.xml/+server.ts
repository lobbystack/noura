import { langTag, translatedPaths } from '$lib/i18n';
import { SITE_UPDATED_ISO } from '$lib/seo';
import { getAllDocs } from '$lib/server/docs';
import { latestRelease } from '$lib/server/release';
import { siteConfig } from '$lib/site-config';
import type { RequestHandler } from './$types';

export const prerender = true;
export const trailingSlash = 'never';

const abs = (path: string) => new URL(path, siteConfig.marketingUrl).href;
const legalPaths = new Set(['/privacy/', '/terms/', '/cookies/']);

function urlEntry(
	loc: string,
	lastmod: string,
	enUrl: string,
	frUrl: string,
): string {
	return [
		'\t<url>',
		`\t\t<loc>${loc}</loc>`,
		`\t\t<lastmod>${lastmod}</lastmod>`,
		`\t\t<xhtml:link rel="alternate" hreflang="${langTag.en}" href="${enUrl}" />`,
		`\t\t<xhtml:link rel="alternate" hreflang="${langTag.fr}" href="${frUrl}" />`,
		`\t\t<xhtml:link rel="alternate" hreflang="x-default" href="${enUrl}" />`,
		'\t</url>',
	].join('\n');
}

function singleUrlEntry(loc: string, lastmod: string): string {
	return [
		'\t<url>',
		`\t\t<loc>${loc}</loc>`,
		`\t\t<lastmod>${lastmod}</lastmod>`,
		'\t</url>',
	].join('\n');
}

export const GET: RequestHandler = async () => {
	const release = await latestRelease();
	const homeDate =
		release && release.date > SITE_UPDATED_ISO
			? release.date
			: SITE_UPDATED_ISO;

	const entries = translatedPaths.flatMap((enPath) => {
		const enUrl = abs(enPath);
		const frUrl = abs(`/fr${enPath}`);
		const lastmod =
			enPath === '/'
				? homeDate
				: legalPaths.has(enPath)
					? siteConfig.legal.effectiveDate
					: SITE_UPDATED_ISO;
		return [
			urlEntry(enUrl, lastmod, enUrl, frUrl),
			urlEntry(frUrl, lastmod, enUrl, frUrl),
		];
	});

	const docPaths = new Set<string>(['/docs/']);
	for (const doc of getAllDocs()) {
		docPaths.add(doc.href);
	}
	const docEntries = [...docPaths].map((path) =>
		singleUrlEntry(abs(path), SITE_UPDATED_ISO),
	);

	const xml = [
		'<?xml version="1.0" encoding="UTF-8"?>',
		'<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"',
		'\txmlns:xhtml="http://www.w3.org/1999/xhtml">',
		...entries,
		...docEntries,
		'</urlset>',
		'',
	].join('\n');

	return new Response(xml, {
		headers: {
			'content-type': 'application/xml; charset=utf-8',
		},
	});
};
