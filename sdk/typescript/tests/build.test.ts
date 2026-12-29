// A build puts its component in place even while another program has the
// old one open, which Windows refuses for as long as it stays open.
import { readFile, readdir, rename, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { expect, test } from 'vitest';

import { replace } from '../packages/plugin-cli/src/build.js';
import { inTemporaryFolder } from './support/kit.js';

/** A rename that Windows refuses the first `times` times. */
function refused(times: number): typeof rename {
	return async (from, to) => {
		if (times-- > 0) {
			throw Object.assign(new Error('EPERM: operation not permitted'), {
				code: 'EPERM',
			});
		}
		await rename(from, to);
	};
}

async function withBuild(
	use: (staged: string, component: string, folder: string) => Promise<void>,
): Promise<void> {
	await inTemporaryFolder(async (folder) => {
		const component = join(folder, 'plugin.wasm');
		const staged = join(folder, 'plugin.wasm.1.tmp');
		await writeFile(component, 'old');
		await writeFile(staged, 'new');
		await use(staged, component, folder);
	});
}

test('a component that is open for a moment is still replaced', async () => {
	await withBuild(async (staged, component, folder) => {
		await replace(staged, component, { move: refused(3), windows: true });

		expect(await readFile(component, 'utf8')).toBe('new');
		expect(await readdir(folder)).toEqual(['plugin.wasm']);
	});
});

test('a component that stays open fails the build and says why', async () => {
	await withBuild(async (staged, component, folder) => {
		await expect(
			replace(staged, component, {
				move: refused(Infinity),
				windows: true,
				patience: 60,
			}),
		).rejects.toThrow(/plugin\.wasm, because another program has it open/);

		expect(await readFile(component, 'utf8')).toBe('old');
		expect(await readdir(folder)).toEqual(['plugin.wasm']);
	});
});

test('elsewhere a refused rename fails at once', async () => {
	await withBuild(async (staged, component) => {
		await expect(
			replace(staged, component, { move: refused(1), windows: false }),
		).rejects.toThrow('EPERM');
	});
});
