import { readdirSync } from 'node:fs';
import { join } from 'node:path';
import adapter from '@sveltejs/adapter-static';

function hasNestedDocs(dir, isRoot = true) {
	try {
		for (const entry of readdirSync(dir, { withFileTypes: true })) {
			const full = join(dir, entry.name);
			if (entry.isDirectory()) {
				if (hasNestedDocs(full, false)) return true;
			} else if (
				entry.name.endsWith('.md') &&
				!(isRoot && entry.name === 'index.md')
			) {
				return true;
			}
		}
	} catch {
		return false;
	}
	return false;
}

/** @type {import('@sveltejs/kit').Config} */
const config = {
	compilerOptions: { runes: true },
	kit: {
		// Cloudflare Pages serves 404.html with a 404 status for unknown paths.
		// Without it, Pages serves the homepage with a 200 for every URL.
		adapter: adapter({ precompress: true, fallback: '404.html' }),
		inlineStyleThreshold: 10240,
		prerender: {
			handleUnseenRoutes: ({ routes, message }) => {
				// Before nested docs exist under src/content/docs/, /docs/[...slug]
				// has zero entries to prerender.
				const onlyEmptyDocs =
					routes.length === 1 &&
					routes[0] === '/docs/[...slug]' &&
					!hasNestedDocs(join(import.meta.dirname, 'src/content/docs'));
				if (onlyEmptyDocs) return;
				throw new Error(message);
			},
		},
	},
};

export default config;
