/**
 * schema.org data for search engines and AI assistants. Each page renders the
 * result of `jsonLd` with `{@html}` inside `<svelte:head>`.
 */
import { siteConfig } from '$lib/site-config';

const site = siteConfig.marketingUrl;

/** IDs that let one page's nodes point at another's. */
export const ids = {
	organization: `${site}#organization`,
	website: `${site}#website`,
	app: `${site}#app`,
	source: `${site}#source`,
} as const;

/**
 * A `<script type="application/ld+json">` tag holding `data`. Escapes `<` so
 * no string in the data can close the tag.
 */
export const jsonLd = (data: object) =>
	`<script type="application/ld+json">${JSON.stringify(data).replace(/</g, '\\u003c')}</script>`;

export const faqPage = (
	faqs: ReadonlyArray<{ question: string; answer: string }>,
	inLanguage: string,
) => ({
	'@type': 'FAQPage',
	inLanguage,
	mainEntity: faqs.map(({ question, answer }) => ({
		'@type': 'Question',
		name: question,
		acceptedAnswer: { '@type': 'Answer', text: answer },
	})),
});

/** Who makes noura, the site, the app and its source code. */
export function productGraph(options: {
	description: string;
	version?: string;
	releaseNotes?: string;
}) {
	const license = 'https://opensource.org/license/mit';
	return [
		{
			'@type': 'Organization',
			'@id': ids.organization,
			name: siteConfig.legal.entity,
			email: siteConfig.legal.contactEmail,
			address: {
				'@type': 'PostalAddress',
				addressRegion: 'QC',
				addressCountry: 'CA',
			},
		},
		{
			'@type': 'WebSite',
			'@id': ids.website,
			url: site,
			name: 'noura',
			inLanguage: 'en',
			publisher: { '@id': ids.organization },
		},
		{
			'@type': 'SoftwareApplication',
			'@id': ids.app,
			name: 'noura',
			description: options.description,
			url: site,
			image: `${site}logo.png`,
			screenshot: `${site}og.png`,
			applicationCategory: 'ProductivityApplication',
			applicationSubCategory: 'Note-taking and task management',
			operatingSystem: siteConfig.downloads
				.map((download) => download.platform)
				.join(', '),
			...(options.version && { softwareVersion: options.version }),
			...(options.releaseNotes && { releaseNotes: options.releaseNotes }),
			downloadUrl: siteConfig.releasesUrl,
			license,
			isAccessibleForFree: true,
			offers: {
				'@type': 'Offer',
				price: '0',
				priceCurrency: 'USD',
			},
			publisher: { '@id': ids.organization },
			sameAs: [siteConfig.githubUrl],
		},
		{
			'@type': 'SoftwareSourceCode',
			'@id': ids.source,
			name: 'noura',
			codeRepository: siteConfig.githubUrl,
			programmingLanguage: 'Rust',
			license,
			targetProduct: { '@id': ids.app },
		},
	];
}
