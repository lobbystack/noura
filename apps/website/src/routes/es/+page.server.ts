import { latestRelease } from '$lib/server/release';
import type { PageServerLoad } from './$types';

const longDateEs = (isoDate: string) =>
	new Intl.DateTimeFormat('es-ES', {
		dateStyle: 'long',
		timeZone: 'UTC',
	}).format(new Date(`${isoDate}T00:00:00Z`));

export const load: PageServerLoad = async () => {
	const release = await latestRelease();
	return {
		release: release && { ...release, longDate: longDateEs(release.date) },
	};
};
