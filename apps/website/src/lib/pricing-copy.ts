/**
 * Words on the pricing page, one entry per language. Prices and limits come
 * from `plans.ts`, so each language only words them.
 */
import type { Locale, Period, Plan, PlanKey } from '$lib/plans';

/** A link the page fills in: a site route or an outside URL. */
export type LinkTarget =
	| { route: 'terms' | 'refunds' | 'privacy' | 'download' }
	| { href: 'selfHosting' | 'email' };

export interface PricingCopy {
	title: string;
	description: string;
	kicker: string;
	heading: [string, string];
	intro: string;
	periodLegend: string;
	periods: Record<Period, string>;
	save: string;
	plans: Record<PlanKey, { name: string; summary: string }>;
	freePrice: string;
	perMonth: (period: Period, yearlyTotal: string) => string;
	getPlan: (name: string) => string;
	freeButton: string;
	freeNote: string;
	renewal: (period: Period, amount: string) => string;
	limits: (plan: Plan, size: (mb: number) => string) => string[];
	addon: (period: Period, monthly: string, yearlyTotal: string) => string;
	addonLink: string;
	includedHeading: string;
	included: string[];
	finePrint: [string, string, string, string, string];
	compareHeading: string;
	compareRows: {
		billedYearly: string;
		billedMonthly: string;
		perYear: (amount: string) => string;
		perMonth: (amount: string) => string;
		workspaces: string;
		storage: string;
		storageOr: (small: string, large: string) => string;
		largestFile: string;
		members: string;
		devices: string;
		unlimited: string;
		encryption: string;
		includedValue: string;
	};
	compareNote: (period: Period, amount: string) => string;
	saleHeading: string;
	saleIntro: string;
	saleSeller: string;
	sale: ReadonlyArray<{ term: string; detail: string }>;
	saleLink: string;
	startKicker: string;
	startHeading: string;
	steps: ReadonlyArray<{ title: string; body: string }>;
	faqKicker: string;
	faqHeading: string;
	faqMore: string;
	faqs: ReadonlyArray<{
		question: string;
		answer: string;
		link?: { label: string; target: LinkTarget };
	}>;
}

const en: PricingCopy = {
	title: 'Pricing · noura',
	description:
		'The noura app is free. Sync is optional and end-to-end encrypted: Free with 100 MB, Standard from $4 a month, and Plus from $8 a month, in US dollars.',
	kicker: 'Pricing',
	heading: ['The app is free.', 'Sync is optional.'],
	intro:
		'Use noura offline with no account, at no cost. Add end-to-end encrypted sync to keep your workspaces on every device and share them with others.',
	periodLegend: 'Billing period',
	periods: { year: 'Yearly', month: 'Monthly' },
	save: 'Save 20%',
	plans: {
		free: { name: 'Free', summary: 'Sync one workspace on all your devices.' },
		standard: {
			name: 'Standard',
			summary: 'More room for one workspace and a bigger team.',
		},
		plus: {
			name: 'Plus',
			summary: 'Several workspaces, large files, and room to grow.',
		},
	},
	freePrice: 'with a free account',
	perMonth: (period, yearlyTotal) =>
		period === 'year'
			? `per month, billed yearly at ${yearlyTotal}`
			: 'per month, billed monthly',
	getPlan: (name) => `Get ${name}`,
	freeButton: 'Download and turn on sync',
	freeNote: 'No payment details needed.',
	renewal: (period, amount) =>
		period === 'year'
			? `Renews every year at ${amount} plus tax until you cancel.`
			: `Renews every month at ${amount} plus tax until you cancel.`,
	limits: (plan, size) => [
		plan.workspaces === 1
			? '1 synced workspace'
			: `${plan.workspaces} synced workspaces`,
		plan.storageUpgradeMb
			? `${size(plan.storageMb)} of storage, or ${size(plan.storageUpgradeMb)}`
			: `${size(plan.storageMb)} of storage`,
		`Files up to ${size(plan.fileMb)}`,
		`Up to ${plan.members} members per workspace`,
	],
	addon: (period, monthly, yearlyTotal) =>
		period === 'year'
			? `Plus with 100 GB: ${monthly} per month, billed yearly at ${yearlyTotal}.`
			: `Plus with 100 GB: ${monthly} per month, billed monthly.`,
	addonLink: 'Get 100 GB',
	includedHeading: 'Every plan includes',
	included: [
		'End-to-end encryption',
		'Unlimited devices',
		'Version history, kept within your storage',
		'Joining other people’s workspaces, free',
	],
	finePrint: [
		'Prices in US dollars, per person. Sales tax or VAT is added at checkout where it applies. Read the ',
		'subscription terms',
		' and the ',
		'refund policy',
		'.',
	],
	compareHeading: 'Compare plans',
	compareRows: {
		billedYearly: 'Billed yearly',
		billedMonthly: 'Billed monthly',
		perYear: (amount) => `${amount} a year`,
		perMonth: (amount) => `${amount} a month`,
		workspaces: 'Synced workspaces you own',
		storage: 'Storage',
		storageOr: (small, large) => `${small} or ${large}`,
		largestFile: 'Largest file',
		members: 'Members per workspace',
		devices: 'Devices',
		unlimited: 'Unlimited',
		encryption: 'End-to-end encryption',
		includedValue: 'Included',
	},
	compareNote: (period, amount) =>
		period === 'year'
			? `Plus with 100 GB costs ${amount} a year. Storage counts only for the workspaces you own.`
			: `Plus with 100 GB costs ${amount} a month. Storage counts only for the workspaces you own.`,
	saleHeading: 'Before you buy',
	saleIntro: 'The main terms of a paid plan, in one place.',
	saleSeller: 'Seller',
	sale: [
		{
			term: 'Service',
			detail:
				'End-to-end encrypted sync of your noura workspaces through our servers, with the limits of the plan you choose. It starts as soon as you pay.',
		},
		{
			term: 'Price',
			detail:
				'In US dollars, per person, as listed above. Sales tax or VAT is added where it applies, and checkout shows the total before you pay. There are no other fees.',
		},
		{
			term: 'Billing and renewal',
			detail:
				'Charged in advance, every month or every year. Your plan renews for the same period until you cancel. Before each yearly renewal, we email you a reminder.',
		},
		{
			term: 'Cancellation',
			detail:
				'Cancel at any time with the button in your account or by email. Your plan runs to the end of the period you paid for, then moves to Free. If you live in Québec, it ends on the day you cancel, and we refund the unused part.',
		},
		{
			term: 'Refunds',
			detail:
				'A full refund of any charge if you ask within 14 days. Consumers in the EU and UK can also withdraw within 14 days of buying.',
		},
		{
			term: 'Payment',
			detail:
				'Our payment partner takes the payment, charges the tax, and sends your receipt at checkout.',
		},
	],
	saleLink: 'Read the full terms',
	startKicker: 'Start syncing',
	startHeading: 'Three steps in the app.',
	steps: [
		{
			title: 'Install noura',
			body: 'Download the app and open a workspace folder.',
		},
		{
			title: 'Sign in',
			body: 'In Settings > Account, choose Sign in with your browser. A new account starts on Free.',
		},
		{
			title: 'Turn on sync',
			body: 'In Settings > Sync and devices, choose Turn on sync.',
		},
	],
	faqKicker: 'FAQ',
	faqHeading: 'Questions about sync.',
	faqMore: 'Something else? Email',
	faqs: [
		{
			question: 'Do I need an account?',
			answer:
				'Not for the app. noura works offline with no account. Sync needs a free account: an email address, plus a passkey or email sign-in links.',
		},
		{
			question: 'What counts toward my storage?',
			answer:
				'The encrypted files of the workspaces you own, including their version history. A workspace you join counts toward its owner’s storage, not yours.',
		},
		{
			question: 'Can I share a workspace?',
			answer:
				'Yes. Invite people from the app. Joining someone else’s workspace is free on every plan and uses none of your storage. A Free workspace holds up to 4 members, and a Standard or Plus workspace up to 20.',
		},
		{
			question: 'What happens if I go over my limit?',
			answer:
				'Sync pauses new changes until you free up space or upgrade. Your files stay on your computer, and you can keep working in them.',
		},
		{
			question: 'How do I cancel, and can I get a refund?',
			answer:
				'Cancel any time from your account at sync.noura.app. Your plan runs to the end of the period you paid for, then moves to Free. If you live in Québec, it ends on the day you cancel, and we refund the unused part. If you ask within 14 days of a charge, we refund it in full.',
			link: { label: 'Refund policy', target: { route: 'refunds' } },
		},
		{
			question: 'Do prices include tax?',
			answer:
				'Prices are in US dollars, per person. Sales tax or VAT is added at checkout where it applies.',
		},
		{
			question: 'Can I host sync myself?',
			answer:
				'Yes. The sync server is open source under the MIT license, like the app. Run it on your own machine and these plans don’t apply.',
			link: { label: 'Self-hosting guide', target: { href: 'selfHosting' } },
		},
		{
			question: 'Can you read my workspace?',
			answer:
				'No. Your devices encrypt each file before it leaves them, and only your devices and your members’ devices hold the keys. The server stores encrypted data and the details it needs to sync it, such as sizes and who belongs to a workspace.',
			link: { label: 'Privacy policy', target: { route: 'privacy' } },
		},
	],
};

export const pricingCopy = { en } satisfies Partial<
	Record<Locale, PricingCopy>
>;
