import { langTag, type Locale } from '$lib/i18n';
import { plans } from '$lib/plans';
import { siteConfig } from '$lib/site-config';

export type JsonLd = Record<string, unknown>;

export const SITE_UPDATED_ISO = '2026-12-21';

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

const siteUrlByLocale: Record<Locale, string> = {
	en: siteConfig.marketingUrl,
	fr: `${siteConfig.marketingUrl}fr/`,
	es: `${siteConfig.marketingUrl}es/`,
};

export function websiteSchema(locale: Locale): JsonLd {
	return {
		'@context': 'https://schema.org',
		'@type': 'WebSite',
		'@id': `${siteConfig.marketingUrl}#website`,
		name: 'Noura',
		url: siteUrlByLocale[locale],
		inLanguage: langTag[locale],
		publisher: { '@id': `${siteConfig.marketingUrl}#organization` },
	};
}

export interface ReleaseMeta {
	version: string;
	date: string;
	url: string;
}

export function softwareSourceCodeSchema(): JsonLd {
	return {
		'@context': 'https://schema.org',
		'@type': 'SoftwareSourceCode',
		'@id': `${siteConfig.marketingUrl}#source`,
		name: 'Noura',
		codeRepository: siteConfig.githubUrl,
		programmingLanguage: 'Rust',
		license: 'https://opensource.org/license/mit',
		targetProduct: { '@id': `${siteConfig.marketingUrl}#app` },
	};
}

const appCopyByLocale: Record<
	Locale,
	{
		description: string;
		desktopOffer: string;
		freeOffer: string;
		standardOffer: string;
		plusOffer: string;
	}
> = {
	en: {
		description:
			'Open-source, local-first Markdown workspace and shared brain for teams and long-running AI agents. Ready-to-add plugins for Tasks, Projects, Calendar, Graph, Dictation, Meeting Transcription, Chat, and Orbs, plus two-way MCP and AI-built custom plugins in one folder you own.',
		desktopOffer: 'Noura Desktop App (MIT)',
		freeOffer: 'Hosted Encrypted Sync · Free',
		standardOffer: 'Hosted Encrypted Sync · Standard (yearly)',
		plusOffer: 'Hosted Encrypted Sync · Plus (yearly)',
	},
	fr: {
		description:
			'Espace de travail local et libre en Markdown ordinaire servant de cerveau partagé pour les équipes et les agents IA autonomes. Extensions à ajouter pour Tâches, Projets, Calendrier, Graphe, Dictée, Transcription, Chat et Orbs, plus MCP bidirectionnel et création d’extensions dans un dossier à vous.',
		desktopOffer: 'Application de bureau Noura (MIT)',
		freeOffer: 'Synchronisation chiffrée · Gratuit',
		standardOffer: 'Synchronisation chiffrée · Standard (annuel)',
		plusOffer: 'Synchronisation chiffrée · Plus (annuel)',
	},
	es: {
		description:
			'Espacio de trabajo local y de código abierto en Markdown plano que sirve de cerebro compartido para equipos y agentes de IA autónomos. Plugins para añadir: Tareas, Proyectos, Calendario, Grafo, Dictado, Transcripción, Chat y Orbs, además de MCP bidireccional y plugins hechos a medida en una carpeta tuya.',
		desktopOffer: 'Aplicación de escritorio Noura (MIT)',
		freeOffer: 'Sincronización cifrada · Gratis',
		standardOffer: 'Sincronización cifrada · Standard (anual)',
		plusOffer: 'Sincronización cifrada · Plus (anual)',
	},
};

export function softwareApplicationSchema(
	locale: Locale,
	release?: ReleaseMeta | null,
): JsonLd {
	const [freePlan, standardPlan, plusPlan] = plans;
	const copy = appCopyByLocale[locale];
	return {
		'@context': 'https://schema.org',
		'@type': 'SoftwareApplication',
		'@id': `${siteConfig.marketingUrl}#app`,
		name: 'Noura',
		applicationCategory: 'ProductivityApplication',
		applicationSubCategory: 'Collaborative workspace and AI agent software',
		operatingSystem: 'macOS, Windows, Linux',
		isAccessibleForFree: true,
		license: 'https://opensource.org/license/mit',
		url: siteConfig.marketingUrl,
		downloadUrl: siteConfig.releasesUrl,
		image: `${siteConfig.marketingUrl}logo.png`,
		screenshot: `${siteConfig.marketingUrl}og.png`,
		...(release && {
			softwareVersion: release.version,
			releaseNotes: release.url,
		}),
		dateModified:
			release && release.date > SITE_UPDATED_ISO
				? release.date
				: SITE_UPDATED_ISO,
		inLanguage: langTag[locale],
		sameAs: [siteConfig.githubUrl],
		description: copy.description,
		publisher: { '@id': `${siteConfig.marketingUrl}#organization` },
		offers: [
			{
				'@type': 'Offer',
				name: copy.desktopOffer,
				price: '0',
				priceCurrency: 'USD',
				availability: 'https://schema.org/InStock',
				url: `${siteConfig.marketingUrl}#download`,
			},
			{
				'@type': 'Offer',
				name: copy.freeOffer,
				price: String(freePlan.monthly.year),
				priceCurrency: 'USD',
				availability: 'https://schema.org/InStock',
				url: `${siteConfig.marketingUrl}pricing/`,
			},
			{
				'@type': 'Offer',
				name: copy.standardOffer,
				price: String(standardPlan.monthly.year),
				priceCurrency: 'USD',
				availability: 'https://schema.org/InStock',
				url: `${siteConfig.marketingUrl}pricing/`,
			},
			{
				'@type': 'Offer',
				name: copy.plusOffer,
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

export function blogPostingSchema(post: {
	headline: string;
	description: string;
	url: string;
	datePublished: string;
	dateModified: string;
	locale: Locale;
	image: string;
}): JsonLd {
	return {
		'@context': 'https://schema.org',
		'@type': 'BlogPosting',
		headline: post.headline,
		description: post.description,
		url: post.url,
		mainEntityOfPage: {
			'@type': 'WebPage',
			'@id': post.url,
		},
		datePublished: post.datePublished,
		dateModified: post.dateModified,
		inLanguage: langTag[post.locale],
		image: post.image,
		author: { '@id': `${siteConfig.marketingUrl}#organization` },
		publisher: { '@id': `${siteConfig.marketingUrl}#organization` },
	};
}
