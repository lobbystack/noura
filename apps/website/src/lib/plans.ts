/**
 * Sync plan facts shared by every language of the pricing page. Copy lives in
 * `pricing-copy.ts`; change a price or a limit here and every page follows.
 */
import type { Locale } from '$lib/i18n';
import { siteConfig } from '$lib/site-config';

export type { Locale };
export type Period = 'year' | 'month';
export type PlanKey = 'free' | 'standard' | 'plus';

export interface Plan {
	key: PlanKey;
	/** Price per month in USD for each billing period. */
	monthly: Record<Period, number>;
	/** Plan IDs the upgrade page takes. Free has none. */
	planId?: Record<Period, string>;
	workspaces: number;
	storageMb: number;
	/** Storage of the larger option of the same plan, when it has one. */
	storageUpgradeMb?: number;
	fileMb: number;
	members: number;
	featured?: boolean;
}

export const plans: ReadonlyArray<Plan> = [
	{
		key: 'free',
		monthly: { year: 0, month: 0 },
		workspaces: 1,
		storageMb: 100,
		fileMb: 5,
		members: 4,
	},
	{
		key: 'standard',
		monthly: { year: 4, month: 5 },
		planId: { year: 'standard_year', month: 'standard_month' },
		workspaces: 1,
		storageMb: 1_000,
		fileMb: 5,
		members: 20,
	},
	{
		key: 'plus',
		monthly: { year: 8, month: 10 },
		planId: { year: 'plus_year', month: 'plus_month' },
		workspaces: 10,
		storageMb: 10_000,
		storageUpgradeMb: 100_000,
		fileMb: 200,
		members: 20,
		featured: true,
	},
];

/** Plus with 100 GB of storage instead of 10 GB. */
export const plus100 = {
	monthly: { year: 16, month: 20 } satisfies Record<Period, number>,
	planId: {
		year: 'plus_100gb_year',
		month: 'plus_100gb_month',
	} satisfies Record<Period, string>,
};

/** What one charge costs for a billing period. */
export const charge = (monthly: Record<Period, number>, period: Period) =>
	period === 'year' ? monthly.year * 12 : monthly.month;

export const upgradeUrl = (planId: string) =>
	`${siteConfig.syncUrl}account/upgrade?plan=${planId}`;

const intlLocale: Record<Locale, string> = {
	en: 'en-US',
	fr: 'fr-CA',
	es: 'es-ES',
};

export const formatUsd = (amount: number, locale: Locale) =>
	new Intl.NumberFormat(intlLocale[locale], {
		style: 'currency',
		currency: 'USD',
		maximumFractionDigits: 0,
	}).format(amount);

const sizeUnits: Record<Locale, { mb: string; gb: string }> = {
	en: { mb: 'MB', gb: 'GB' },
	fr: { mb: 'Mo', gb: 'Go' },
	es: { mb: 'MB', gb: 'GB' },
};

export const formatSize = (mb: number, locale: Locale) => {
	const units = sizeUnits[locale];
	return mb >= 1_000 ? `${mb / 1_000} ${units.gb}` : `${mb} ${units.mb}`;
};
