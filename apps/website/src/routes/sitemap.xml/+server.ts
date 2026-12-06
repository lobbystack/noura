import { langTag, translatedPaths } from '$lib/i18n';
import { SITE_UPDATED_ISO } from '$lib/seo';
import { siteConfig } from '$lib/site-config';
import type { RequestHandler } from './$types';

export const prerender = true;
export const trailingSlash = 'never';

const abs = (path: string) => new URL(path, siteConfig.marketingUrl).href;

function urlEntry(loc: string, enUrl: string, frUrl: string): string {
	return [
		'\t<url>',
		`\t\t<loc>${loc}</loc>`,
		`\t\t<lastmod>${SITE_UPDATED_ISO}</lastmod>`,
		`\t\t<xhtml:link rel="alternate" hreflang="${langTag.en}" href="${enUrl}" />`,
		`\t\t<xhtml:link rel="alternate" hreflang="${langTag.fr}" href="${frUrl}" />`,
		`\t\t<xhtml:link rel="alternate" hreflang="x-default" href="${enUrl}" />`,
		'\t</url>',
	].join('\n');
}

export const GET: RequestHandler = () => {
	const entries = translatedPaths.flatMap((enPath) => {
		const enUrl = abs(enPath);
		const frUrl = abs(`/fr${enPath}`);
		return [urlEntry(enUrl, enUrl, frUrl), urlEntry(frUrl, enUrl, frUrl)];
	});

	const xml = [
		'<?xml version="1.0" encoding="UTF-8"?>',
		'<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"',
		'\txmlns:xhtml="http://www.w3.org/1999/xhtml">',
		...entries,
		'</urlset>',
		'',
	].join('\n');

	return new Response(xml, {
		headers: {
			'content-type': 'application/xml; charset=utf-8',
		},
	});
};
