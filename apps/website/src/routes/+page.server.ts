import { latestRelease, longDate } from '$lib/server/release';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = async () => {
	const release = await latestRelease();
	return {
		release: release && { ...release, longDate: longDate(release.date) },
	};
};
