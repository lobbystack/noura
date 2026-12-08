import { defineConfig } from 'vitest/config';

export default defineConfig({
	test: {
		// Starting the mock host takes 0.6 s on a fast machine and 5 s on a busy, slow one.
		testTimeout: 30_000,
		hookTimeout: 30_000,
	},
});
