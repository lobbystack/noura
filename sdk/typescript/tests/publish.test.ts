// What the packages need before npm takes them: the files npm shows, the
// repository its provenance names, and one version, the plugin interface's.
import { existsSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, test } from 'vitest';

import { KIT } from './support/kit.js';

const PACKAGES = ['create-plugin', 'mock-host', 'plugin-cli', 'plugin-types'];
const REPOSITORY = join(KIT, '../..');

const read = (path: string) => readFileSync(path, 'utf8');
const wit = read(join(REPOSITORY, 'crates/plugin-sdk/wit/plugin.wit'));
const INTERFACE = /^package noura:plugin@([^;]+);/m.exec(wit)?.[1];

test.each(PACKAGES)('%s is ready for npm', (name) => {
	const folder = join(KIT, 'packages', name);
	const manifest = JSON.parse(read(join(folder, 'package.json')));

	expect(manifest).toMatchObject({
		name: `@nouraapp/${name}`,
		license: 'MIT',
		publishConfig: { access: 'public' },
		repository: {
			url: 'git+https://github.com/lobbystack/noura.git',
			directory: `sdk/typescript/packages/${name}`,
		},
	});
	expect(manifest.description).toBeTruthy();
	expect(manifest.homepage).toMatch(/^https:/);
	expect(manifest.private).toBeUndefined();
	expect(existsSync(join(folder, 'README.md'))).toBe(true);
	expect(read(join(folder, 'LICENSE'))).toBe(read(join(REPOSITORY, 'LICENSE')));
});

test('the packages and the template name the version of the interface', () => {
	expect(INTERFACE).toBeDefined();
	for (const name of PACKAGES) {
		const manifest = JSON.parse(
			read(join(KIT, 'packages', name, 'package.json')),
		);
		expect(manifest.version, name).toBe(INTERFACE);
		for (const kind of ['dependencies', 'devDependencies']) {
			for (const [other, version] of Object.entries(manifest[kind] ?? {})) {
				if (other.startsWith('@nouraapp/')) {
					expect(version, `${name} needs ${other}`).toBe(INTERFACE);
				}
			}
		}
	}
	expect(
		read(join(KIT, 'packages/create-plugin/template/plugin.toml')),
	).toContain(`interface-version = "${INTERFACE}"`);
	expect(read(join(KIT, 'packages/plugin-types/README.md'))).toContain(
		`'@nouraapp/plugin-types/${INTERFACE}'`,
	);
});
