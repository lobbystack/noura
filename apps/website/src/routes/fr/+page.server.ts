import { latestRelease } from '$lib/server/release';
import type { PageServerLoad } from './$types';

const longDateFr = (isoDate: string) =>
	new Intl.DateTimeFormat('fr-CA', {
		dateStyle: 'long',
		timeZone: 'UTC',
	}).format(new Date(`${isoDate}T00:00:00Z`));

export const load: PageServerLoad = async () => {
	const release = await latestRelease();
	return {
		release: release && { ...release, longDate: longDateFr(release.date) },
	};
};
