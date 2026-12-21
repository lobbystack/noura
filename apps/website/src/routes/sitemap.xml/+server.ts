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
	esUrl: string,
): string {
	return [
		'\t<url>',
		`\t\t<loc>${loc}</loc>`,
		`\t\t<lastmod>${lastmod}</lastmod>`,
		`\t\t<xhtml:link rel="alternate" hreflang="${langTag.en}" href="${enUrl}" />`,
		`\t\t<xhtml:link rel="alternate" hreflang="${langTag.fr}" href="${frUrl}" />`,
		`\t\t<xhtml:link rel="alternate" hreflang="${langTag.es}" href="${esUrl}" />`,
		`\t\t<xhtml:link rel="alternate" hreflang="x-default" href="${enUrl}" />`,
		'\t</url>',
	].join('\n');
}

function docUrlEntry(
	loc: string,
	lastmod: string,
	alternates: ReadonlyArray<{ hreflang: string; href: string }>,
	xDefault?: string,
): string {
	return [
		'\t<url>',
		`\t\t<loc>${loc}</loc>`,
		`\t\t<lastmod>${lastmod}</lastmod>`,
		...alternates.map(
			(alt) =>
				`\t\t<xhtml:link rel="alternate" hreflang="${alt.hreflang}" href="${alt.href}" />`,
		),
		...(xDefault
			? [`\t\t<xhtml:link rel="alternate" hreflang="x-default" href="${xDefault}" />`]
			: []),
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
		const esUrl = abs(`/es${enPath}`);
		const lastmod =
			enPath === '/'
				? homeDate
				: legalPaths.has(enPath)
					? siteConfig.legal.effectiveDate
					: SITE_UPDATED_ISO;
		return [
			urlEntry(enUrl, lastmod, enUrl, frUrl, esUrl),
			urlEntry(frUrl, lastmod, enUrl, frUrl, esUrl),
			urlEntry(esUrl, lastmod, enUrl, frUrl, esUrl),
		];
	});

	const enDocs = new Map<string, string>(
		getAllDocs('en').map((doc) => [doc.slug, doc.href]),
	);
	const frDocs = new Map<string, string>(
		getAllDocs('fr').map((doc) => [doc.slug, doc.href]),
	);
	const esDocs = new Map<string, string>(
		getAllDocs('es').map((doc) => [doc.slug, doc.href]),
	);
	const allDocSlugs = new Set<string>([
		...enDocs.keys(),
		...frDocs.keys(),
		...esDocs.keys(),
	]);
	const docEntries = [...allDocSlugs].flatMap((slug) => {
		const enHref = enDocs.get(slug);
		const frHref = frDocs.get(slug);
		const esHref = esDocs.get(slug);
		const available: Array<{ hreflang: string; href: string }> = [];
		if (enHref) available.push({ hreflang: langTag.en, href: abs(enHref) });
		if (frHref) available.push({ hreflang: langTag.fr, href: abs(frHref) });
		if (esHref) available.push({ hreflang: langTag.es, href: abs(esHref) });
		if (available.length > 1) {
			const xDefault = enHref ? abs(enHref) : undefined;
			return available.map((entry) =>
				docUrlEntry(entry.href, SITE_UPDATED_ISO, available, xDefault),
			);
		}
		const onlyHref = enHref ?? frHref ?? esHref;
		return onlyHref ? [singleUrlEntry(abs(onlyHref), SITE_UPDATED_ISO)] : [];
	});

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
