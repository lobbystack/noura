import type { Handle } from '@sveltejs/kit';
import { langTag, localeFromPath } from '$lib/i18n';

/** Sets `<html lang>` for each prerendered page from its path. */
export const handle: Handle = ({ event, resolve }) =>
	resolve(event, {
		transformPageChunk: ({ html }) =>
			html.replace('%lang%', langTag[localeFromPath(event.url.pathname)]),
	});
