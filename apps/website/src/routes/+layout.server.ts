import { getTabHref } from '$lib/server/docs';
import type { LayoutServerLoad } from './$types';

export const load: LayoutServerLoad = () => ({
	docsLinks: {
		selfHosting: getTabHref('self-hosting'),
	},
});
