import adapter from '@sveltejs/adapter-static';

/** @type {import('@sveltejs/kit').Config} */
const config = {
	compilerOptions: { runes: true },
	kit: {
		// Cloudflare Pages serves 404.html with a 404 status for unknown paths.
		// Without it, Pages serves the homepage with a 200 for every URL.
		adapter: adapter({ precompress: true, fallback: '404.html' }),
		inlineStyleThreshold: 10240,
	},
};

export default config;
