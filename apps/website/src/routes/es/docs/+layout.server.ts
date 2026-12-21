import { getDocsNav } from '$lib/server/docs';
import type { LayoutServerLoad } from './$types';

export const load: LayoutServerLoad = () => ({
	tabs: getDocsNav('es'),
});
