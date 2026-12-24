// Publishes the kit's packages to a registry on this computer, then follows
// "Start a plugin" in docs/plugins/README.md word for word from an empty
// home folder: it creates the project, installs it and starts dev mode.
// Then it checks, tests and packages the project, as an author would.
//
// NOURA_KIT_REGISTRY names a registry that holds the packages already, such
// as https://registry.npmjs.org/, to follow the guide against that one.
import { execFileSync, spawn } from 'node:child_process';
import {
	existsSync,
	mkdirSync,
	mkdtempSync,
	readFileSync,
	rmSync,
	writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { startRegistry } from './registry.mjs';

const SCOPE = '@nouraapp';
const kit = join(dirname(fileURLToPath(import.meta.url)), '..');
const guide = join(kit, '../../docs/plugins/README.md');
const work = mkdtempSync(join(tmpdir(), 'noura-published-'));
const home = join(work, 'home');
mkdirSync(home);

/** The environment of an author who has only Node: no npm settings of yours. */
const env = {
	...Object.fromEntries(
		Object.entries(process.env).filter(([name]) => !/^npm_/i.test(name)),
	),
	PATH: (process.env.PATH ?? '')
		.split(delimiter)
		.filter((folder) => !folder.includes('node_modules'))
		.join(delimiter),
	HOME: home,
	USERPROFILE: home,
	NPM_CONFIG_USERCONFIG: join(home, '.npmrc'),
	NPM_CONFIG_CACHE: join(home, '.npm'),
	NPM_CONFIG_UPDATE_NOTIFIER: 'false',
	// The guide's reader presses Enter when npx asks to install the package.
	NPM_CONFIG_YES: 'true',
};

/** Run one line of a shell in `cwd`. The registry answers meanwhile. */
function run(line, cwd) {
	console.log(`\n$ ${line}`);
	const child = spawn(line, {
		cwd,
		env,
		shell: true,
		stdio: ['ignore', 'inherit', 'inherit'],
	});
	return new Promise((done, fail) => {
		child.on('error', fail);
		child.on('exit', (code) =>
			code === 0 ? done() : fail(new Error(`${line} ended with ${code}.`)),
		);
	});
}

/** The shell lines under the guide's heading `heading`. */
function guideLines(heading) {
	const text = readFileSync(guide, 'utf8');
	const section = text.split(`\n## ${heading}\n`)[1]?.split('\n## ')[0] ?? '';
	return [...section.matchAll(/```sh\n([\s\S]*?)```/g)]
		.flatMap(([, block]) => block.split('\n'))
		.map((line) => line.trim())
		.filter(Boolean);
}

/** Start `line`, and resolve with `until`'s answer once it has one. */
function watch(line, cwd, until) {
	console.log(`\n$ ${line}`);
	const child = spawn(line, {
		cwd,
		env,
		shell: true,
		detached: process.platform !== 'win32',
	});
	const stop = () => {
		if (process.platform === 'win32') {
			execFileSync('taskkill', ['/pid', String(child.pid), '/T', '/F']);
		} else {
			process.kill(-child.pid);
		}
	};
	return new Promise((done, fail) => {
		let output = '';
		let ended = false;
		const finish = (settle, value) => {
			if (!ended) {
				ended = true;
				clearTimeout(limit);
				if (child.exitCode === null) {
					stop();
				}
				settle(value);
			}
		};
		const limit = setTimeout(
			() => finish(fail, new Error(`${line} didn't finish in time.`)),
			120_000,
		);
		const read = (chunk) => {
			process.stdout.write(chunk);
			output += chunk;
			if (until(output)) {
				finish(done, output);
			}
		};
		child.stdout.on('data', read);
		child.stderr.on('data', read);
		child.on('exit', (code) =>
			finish(fail, new Error(`${line} ended with ${code}.`)),
		);
	});
}

const named = process.env.NOURA_KIT_REGISTRY;
const registry = named ? undefined : await startRegistry();
try {
	const url = (named ?? registry.url).replace(/\/$/, '');
	writeFileSync(join(home, '.npmrc'), `${SCOPE}:registry=${url}/\n`);
	if (registry) {
		// npm wants a login before it publishes. This registry takes any.
		const login = join(work, 'publish.npmrc');
		writeFileSync(
			login,
			`${SCOPE}:registry=${url}/\n${url.replace('http:', '')}/:_authToken=local\n`,
		);
		await run(`npm publish --workspaces --userconfig "${login}"`, kit);
		if (registry.packages.size !== 4) {
			throw new Error('npm publish left out a package.');
		}
	}

	const lines = guideLines('Start a plugin');
	const [create, enter, ...rest] = lines;
	const folder = /^cd (\S+)$/.exec(enter ?? '')?.[1];
	if (!create?.startsWith('npx ') || !folder || rest.at(-1) !== 'npm run dev') {
		throw new Error(
			`The guide's first steps changed, so this script can't follow them: ${lines.join('; ')}`,
		);
	}
	await run(create, work);
	const project = join(work, folder);
	for (const line of rest.slice(0, -1)) {
		await run(line, project);
	}
	const source = join(project, 'src/plugin.ts');
	let saved = false;
	await watch(rest.at(-1), project, (output) => {
		const builds = output.match(/^Built /gm)?.length ?? 0;
		if (!saved && output.includes('Waiting for changes')) {
			saved = true;
			writeFileSync(source, `${readFileSync(source, 'utf8')}\n`);
		}
		return builds === 2;
	});

	await run('npm run check', project);
	await run('npm test', project);
	await run('npm run package', project);
	for (const file of ['dist/plugin.wasm', `dist/${folder}-0.1.0.noura-plugin.zip`]) {
		if (!existsSync(join(project, file))) {
			throw new Error(`The published kit didn't write ${file}.`);
		}
	}
	console.log("\nThe guide's commands work with the published packages.");
} finally {
	registry?.close();
	rmSync(work, { recursive: true, force: true, maxRetries: 5 });
}
