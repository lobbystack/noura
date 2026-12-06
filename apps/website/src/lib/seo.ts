import type { Locale } from '$lib/i18n';
import { plans } from '$lib/plans';
import { siteConfig } from '$lib/site-config';

export type JsonLd = Record<string, unknown>;

export const SITE_UPDATED_ISO = '2026-12-06';

export function serializeJsonLd(data: JsonLd): string {
	return JSON.stringify(data).replace(/</g, '\\u003c');
}

export function organizationSchema(): JsonLd {
	return {
		'@context': 'https://schema.org',
		'@type': 'Organization',
		'@id': `${siteConfig.marketingUrl}#organization`,
		name: 'Noura',
		legalName: siteConfig.legal.entity,
		url: siteConfig.marketingUrl,
		logo: `${siteConfig.marketingUrl}logo.png`,
		email: siteConfig.legal.contactEmail,
		sameAs: [siteConfig.githubUrl],
		address: {
			'@type': 'PostalAddress',
			addressRegion: 'QC',
			addressCountry: 'CA',
		},
	};
}

export function websiteSchema(locale: Locale): JsonLd {
	return {
		'@context': 'https://schema.org',
		'@type': 'WebSite',
		'@id': `${siteConfig.marketingUrl}#website`,
		name: 'Noura',
		url:
			locale === 'fr'
				? `${siteConfig.marketingUrl}fr/`
				: siteConfig.marketingUrl,
		inLanguage: locale === 'fr' ? 'fr-CA' : 'en',
		publisher: { '@id': `${siteConfig.marketingUrl}#organization` },
	};
}

export function softwareApplicationSchema(locale: Locale): JsonLd {
	const [freePlan, standardPlan, plusPlan] = plans;
	return {
		'@context': 'https://schema.org',
		'@type': 'SoftwareApplication',
		'@id': `${siteConfig.marketingUrl}#app`,
		name: 'Noura',
		applicationCategory: 'ProductivityApplication',
		operatingSystem: 'macOS, Windows, Linux',
		isAccessibleForFree: true,
		license: `${siteConfig.githubUrl}/blob/main/LICENSE`,
		url: siteConfig.marketingUrl,
		downloadUrl: `${siteConfig.marketingUrl}#download`,
		screenshot: `${siteConfig.marketingUrl}og.png`,
		dateModified: SITE_UPDATED_ISO,
		inLanguage: locale === 'fr' ? 'fr-CA' : 'en',
		description:
			locale === 'fr'
				? 'Espace de travail libre et local pour notes Markdown, tâches, projets, calendrier, dictée vocale, transcription et IA, assemblé à partir d’extensions WebAssembly.'
				: 'Open-source, local-first desktop workspace for Markdown notes, tasks, projects, calendar, dictation, meeting transcription, and AI, built from WebAssembly plugins.',
		publisher: { '@id': `${siteConfig.marketingUrl}#organization` },
		offers: [
			{
				'@type': 'Offer',
				name:
					locale === 'fr'
						? 'Application de bureau Noura (MIT)'
						: 'Noura Desktop App (MIT)',
				price: '0',
				priceCurrency: 'USD',
				availability: 'https://schema.org/InStock',
				url: `${siteConfig.marketingUrl}#download`,
			},
			{
				'@type': 'Offer',
				name:
					locale === 'fr'
						? 'Synchronisation chiffrée · Gratuit'
						: 'Hosted Encrypted Sync · Free',
				price: String(freePlan.monthly.year),
				priceCurrency: 'USD',
				availability: 'https://schema.org/InStock',
				url: `${siteConfig.marketingUrl}pricing/`,
			},
			{
				'@type': 'Offer',
				name:
					locale === 'fr'
						? 'Synchronisation chiffrée · Standard (annuel)'
						: 'Hosted Encrypted Sync · Standard (yearly)',
				price: String(standardPlan.monthly.year),
				priceCurrency: 'USD',
				availability: 'https://schema.org/InStock',
				url: `${siteConfig.marketingUrl}pricing/`,
			},
			{
				'@type': 'Offer',
				name:
					locale === 'fr'
						? 'Synchronisation chiffrée · Plus (annuel)'
						: 'Hosted Encrypted Sync · Plus (yearly)',
				price: String(plusPlan.monthly.year),
				priceCurrency: 'USD',
				availability: 'https://schema.org/InStock',
				url: `${siteConfig.marketingUrl}pricing/`,
			},
		],
	};
}

export function faqPageSchema(
	items: ReadonlyArray<{ question: string; answer: string }>,
): JsonLd {
	return {
		'@context': 'https://schema.org',
		'@type': 'FAQPage',
		mainEntity: items.map((item) => ({
			'@type': 'Question',
			name: item.question,
			acceptedAnswer: {
				'@type': 'Answer',
				text: item.answer,
			},
		})),
	};
}

export function breadcrumbSchema(
	items: ReadonlyArray<{ name: string; url: string }>,
): JsonLd {
	return {
		'@context': 'https://schema.org',
		'@type': 'BreadcrumbList',
		itemListElement: items.map((item, index) => ({
			'@type': 'ListItem',
			position: index + 1,
			name: item.name,
			item: item.url,
		})),
	};
}
