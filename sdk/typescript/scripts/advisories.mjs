// Runs npm audit on what the published packages install, with no dev
// dependencies, and fails on any advisory of any severity that no exception
// below covers. An exception covers one package, only when the packages
// named in `through` are its only dependents, and only until its date.
import { execFileSync } from 'node:child_process';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const kit = join(dirname(fileURLToPath(import.meta.url)), '..');

const exceptions = [
	{
		// Every tar 7 release has open advisories about extracting crafted
		// archives, fixed only in tar 8. weval 0.5.1 is the only package that
		// installs tar, through jco 1.39.0 and componentize-js, and it needs
		// tar ^7.5.19: its extraction pipes a Node stream into tar.extract(),
		// which tar 8 removed, so an override to tar 8 breaks it. The newest
		// jco (1.43.0) and weval (0.5.1) still need tar 7.
		//
		// No Noura build runs tar. weval uses it only to unpack its own
		// binary, downloaded from its GitHub release, when componentize-js
		// runs with AOT on. jco imports componentize-js only for its
		// StarlingMonkey backend, and @nouraapp/plugin-cli always runs
		// `jco componentize --backend qjs`, where jco refuses `--aot`. So
		// neither weval nor tar is ever loaded.
		//
		// Drop this once weval accepts tar 8, or sooner if the CLI ever uses
		// the StarlingMonkey backend.
		package: 'tar',
		below: 8,
		through: ['@bytecodealliance/weval'],
		until: '2027-01-15',
	},
];

let report;
try {
	report = execFileSync('npm', ['audit', '--omit=dev', '--json'], {
		cwd: kit,
		encoding: 'utf8',
		stdio: ['ignore', 'pipe', 'inherit'],
		shell: process.platform === 'win32',
	});
} catch (error) {
	// npm audit exits with 1 when it finds an advisory.
	report = error.stdout;
}
const { vulnerabilities = {} } = JSON.parse(report);

function installed(name) {
	const lock = JSON.parse(
		execFileSync('npm', ['ls', name, '--omit=dev', '--json', '--all'], {
			cwd: kit,
			encoding: 'utf8',
			stdio: ['ignore', 'pipe', 'inherit'],
			shell: process.platform === 'win32',
		}),
	);
	const versions = new Set();
	const walk = (node) => {
		for (const [dependency, child] of Object.entries(node.dependencies ?? {})) {
			if (dependency === name && child.version) versions.add(child.version);
			walk(child);
		}
	};
	walk(lock);
	return [...versions];
}

const today = new Date().toISOString().slice(0, 10);
const failures = [];
const excepted = [];

/** Why the exception doesn't cover `name`: null with none, '' when it does. */
function uncovered(name, entry) {
	const exception = exceptions.find((rule) => rule.package === name);
	if (!exception) return null;
	if (today > exception.until) {
		return `its exception expired on ${exception.until}`;
	}
	const { effects } = entry;
	if (
		effects.length !== exception.through.length ||
		!effects.every((dependent) => exception.through.includes(dependent))
	) {
		return `it reaches the packages through ${effects.join(', ') || 'nothing'}`;
	}
	const major = (version) => Number(version.split('.')[0]);
	if (installed(name).some((version) => major(version) >= exception.below)) {
		return `version ${exception.below} or later is installed`;
	}
	return '';
}

for (const [name, entry] of Object.entries(vulnerabilities)) {
	// A string in `via` names a dependency whose own entry lists its
	// advisories, so only the objects are advisories of this package.
	const advisories = entry.via.filter((via) => typeof via !== 'string');
	if (advisories.length === 0) continue;
	const reason = uncovered(name, entry);
	for (const via of advisories) {
		const line = `${name}: ${via.url} (${via.severity}, ${via.range}) ${via.title}`;
		if (reason === '') {
			excepted.push(line);
		} else {
			failures.push(reason ? `${line}\n  not excepted: ${reason}` : line);
		}
	}
}

if (excepted.length > 0) {
	console.log(`Excepted, see scripts/advisories.mjs:\n${excepted.join('\n')}\n`);
}
if (failures.length > 0) {
	console.error(`npm audit found advisories:\n${failures.join('\n')}`);
	process.exit(1);
}
console.log(`No advisories outside the exceptions.`);
