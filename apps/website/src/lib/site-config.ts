export type Platform = 'macOS' | 'Windows' | 'Linux';

export interface SiteConfig {
	marketingUrl: string;
	githubUrl: string;
	releasesUrl: string;
	/** The hosted sync service, with a trailing slash. */
	syncUrl: string;
	selfHostingUrl: string;
	/** Legal details shown in the policies. */
	legal: {
		entity: string;
		/**
		 * The place of business. Québec's Consumer Protection Act (s. 54.4) and the
		 * EU Consumer Rights Directive (art. 6) ask for the full street address.
		 */
		address: string;
		/**
		 * A phone number for customers. Both laws above require one before a
		 * paid plan is sold. The pages show it once it's set.
		 */
		phone?: string;
		contactEmail: string;
		privacyOfficer: string;
		privacyOfficerFr: string;
		governingLaw: string;
		governingLawFr: string;
		websiteHost: string;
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
		/** Where the sync server and its data sit, in English and French. */
		syncRegion: string;
		syncRegionFr: string;
		syncHostDpaUrl: string;
		syncHostPrivacyUrl: string;
		/** ISO date (YYYY-MM-DD) the current policies took effect. Update it when they change. */
		effectiveDate: string;
	};
	/**
	 * Optional cookie categories that need consent. Keep this empty while the
	 * site sets no analytics or marketing cookies; the banner then only informs.
	 */
	optionalCookies: ReadonlyArray<{
		id: string;
		label: string;
		purpose: string;
	}>;
	/**
	 * Installers per platform. The release workflow uploads each file under a
	 * stable name, so these links always serve the latest published release.
	 */
	downloads: ReadonlyArray<{
		platform: Platform;
		detail: string;
		url: string;
		alternate?: { label: string; url: string };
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
	selfHostingUrl: `${githubUrl}/blob/main/docs/self-hosting.md`,
	legal: {
		entity: 'Lobbystack Inc.',
		address: 'Saint-Nicolas, Québec, Canada',
		contactEmail: 'hello@noura.app',
		privacyOfficer: 'Raphaël Morency, President',
		privacyOfficerFr: 'Raphaël Morency, président',
		governingLaw: 'the Province of Québec, Canada',
		governingLawFr: 'la province de Québec (Canada)',
		websiteHost: 'Cloudflare',
		paymentProcessor: 'Polar',
		paymentProcessorTermsUrl: 'https://polar.sh/legal/checkout-buyer-terms',
		paymentProcessorPrivacyUrl: 'https://polar.sh/legal/privacy-policy',
		emailProvider: 'Resend',
		syncHost: 'OVHcloud US',
		syncHostEntity: 'OVH US LLC',
		syncRegion: 'Vint Hill, Virginia',
		syncRegionFr: 'Vint Hill, en Virginie',
		syncHostDpaUrl: 'https://us.ovhcloud.com/legal/data-processing-agreement/',
		syncHostPrivacyUrl: 'https://us.ovhcloud.com/legal/privacy-policy/',
		effectiveDate: '2026-11-27',
	},
	optionalCookies: [],
	downloads: [
		{
			platform: 'macOS',
			detail: 'Apple silicon and Intel',
			url: `${latest}/Noura-macOS.dmg`,
			installNote:
				'The app isn’t notarized yet. If macOS blocks the first launch, open System Settings > Privacy & Security and choose Open Anyway.',
		},
		{
			platform: 'Windows',
			detail: 'Windows 10 and 11',
			url: `${latest}/Noura-Windows.msi`,
			installNote:
				'If Windows SmartScreen warns you, choose More info, then Run anyway.',
		},
		{
			platform: 'Linux',
			detail: 'AppImage for x86_64',
			url: `${latest}/Noura-Linux.AppImage`,
			alternate: { label: '.deb', url: `${latest}/Noura-Linux.deb` },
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
