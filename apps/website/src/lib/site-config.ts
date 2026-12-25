import type { DownloadFormat } from '$lib/analytics';

export type Platform = 'macOS' | 'Windows' | 'Linux';

export interface SiteConfig {
	marketingUrl: string;
	githubUrl: string;
	releasesUrl: string;
	/** The hosted sync service, with a trailing slash. */
	syncUrl: string;
	accountUrl: string;
	selfHostingUrl: string;
	/** Legal details shown in the policies. */
	legal: {
		entity: string;
		/** Where the business is, for the site-wide footer. */
		region: string;
		/**
		 * A phone number for customers. Québec's Consumer Protection Act
		 * (s. 54.4) and the EU Consumer Rights Directive (art. 6) require one
		 * before a paid plan is sold. The pages show it once it's set.
		 */
		phone?: string;
		contactEmail: string;
		privacyOfficer: string;
		privacyOfficerFr: string;
		privacyOfficerEs: string;
		governingLaw: string;
		governingLawFr: string;
		governingLawEs: string;
		websiteHost: string;
		/** Cookieless analytics provider and where it stores events. */
		analyticsProvider: string;
		analyticsProviderPrivacyUrl: string;
		analyticsRegion: string;
		analyticsRegionFr: string;
		analyticsRegionEs: string;
		/**
		 * Merchant of record for sync plans: it sells the subscription, takes the
		 * payment, charges tax and issues invoices. Named only in the policies.
		 */
		paymentProcessor: string;
		paymentProcessorTermsUrl: string;
		paymentProcessorPrivacyUrl: string;
		/** Sends sign-in and account email for the hosted sync service. */
		emailProvider: string;
		/** Runs the servers behind the hosted sync service. */
		syncHost: string;
		/** The company that contracts with us for those servers. */
		syncHostEntity: string;
		/** Where the sync server and its data sit, in English, French, and Spanish. */
		syncRegion: string;
		syncRegionFr: string;
		syncRegionEs: string;
		syncHostDpaUrl: string;
		syncHostPrivacyUrl: string;
		/** ISO date (YYYY-MM-DD) the current policies took effect. Update it when they change. */
		effectiveDate: string;
	};
	/**
	 * Installers per platform. The release workflow uploads each file under a
	 * stable name, so these links always serve the latest published release.
	 */
	downloads: ReadonlyArray<{
		platform: Platform;
		format: DownloadFormat;
		detail: string;
		url: string;
		alternates?: Array<{ label: string; format: DownloadFormat; url: string }>;
		/** One short line about a first-launch warning the platform shows. */
		installNote?: string;
	}>;
}

const githubUrl = 'https://github.com/lobbystack/noura';
const latest = `${githubUrl}/releases/latest/download`;

export const siteConfig: SiteConfig = {
	marketingUrl: 'https://noura.app/',
	githubUrl,
	releasesUrl: `${githubUrl}/releases`,
	syncUrl: 'https://sync.noura.app/',
	accountUrl: 'https://sync.noura.app/account',
	selfHostingUrl: `${githubUrl}/blob/main/docs/self-hosting.md`,
	legal: {
		entity: 'Lobbystack Inc.',
		region: 'Québec, Canada',
		contactEmail: 'hello@noura.app',
		privacyOfficer: 'Raphaël Morency, President',
		privacyOfficerFr: 'Raphaël Morency, président',
		privacyOfficerEs: 'Raphaël Morency, presidente',
		governingLaw: 'the Province of Québec, Canada',
		governingLawFr: 'la province de Québec (Canada)',
		governingLawEs: 'la provincia de Québec (Canadá)',
		websiteHost: 'Cloudflare',
		analyticsProvider: 'PostHog',
		analyticsProviderPrivacyUrl: 'https://posthog.com/privacy',
		analyticsRegion: 'United States',
		analyticsRegionFr: 'États-Unis',
		analyticsRegionEs: 'Estados Unidos',
		paymentProcessor: 'Polar',
		paymentProcessorTermsUrl: 'https://polar.sh/legal/checkout-buyer-terms',
		paymentProcessorPrivacyUrl: 'https://polar.sh/legal/privacy-policy',
		emailProvider: 'Resend',
		syncHost: 'OVHcloud US',
		syncHostEntity: 'OVH US LLC',
		syncRegion: 'Vint Hill, Virginia',
		syncRegionFr: 'Vint Hill, en Virginie',
		syncRegionEs: 'Vint Hill, Virginia',
		syncHostDpaUrl: 'https://us.ovhcloud.com/legal/data-processing-agreement/',
		syncHostPrivacyUrl: 'https://us.ovhcloud.com/legal/privacy-policy/',
		effectiveDate: '2026-12-26',
	},
	downloads: [
		{
			platform: 'macOS',
			format: 'dmg',
			detail: 'Apple silicon and Intel',
			url: `${latest}/Noura-macOS.dmg`,
		},
		{
			platform: 'Windows',
			format: 'msi',
			detail: 'Windows 10 and 11',
			url: `${latest}/Noura-Windows.msi`,
			installNote:
				'If Windows SmartScreen warns you, choose More info, then Run anyway.',
		},
		{
			platform: 'Linux',
			format: 'appimage',
			detail: 'AppImage for x86_64',
			url: `${latest}/Noura-Linux.AppImage`,
			alternates: [
				{ label: '.deb', format: 'deb', url: `${latest}/Noura-Linux.deb` },
				{ label: '.rpm', format: 'rpm', url: `${latest}/Noura-Linux.rpm` },
			],
		},
	],
};

/** Best-effort guess for the default download button. Never used for access decisions. */
export function detectPlatform(): Platform | null {
	if (typeof navigator === 'undefined') return null;
	const agent = navigator as Navigator & {
		userAgentData?: { platform?: string };
	};
	const hint = `${agent.userAgentData?.platform ?? ''} ${navigator.userAgent}`;
	if (/iPhone|iPad|Android/i.test(hint)) return null;
	if (/Mac/i.test(hint)) return 'macOS';
	if (/Win/i.test(hint)) return 'Windows';
	if (/Linux|X11/i.test(hint)) return 'Linux';
	return null;
}
