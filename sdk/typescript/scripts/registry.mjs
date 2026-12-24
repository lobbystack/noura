// An npm registry on this computer for one scope, held in memory: it takes
// what `npm publish` sends and answers `npm install`. Every other package
// comes from npm's own registry, since .npmrc points only the scope here.
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';

/** Start the registry. Returns its address, what it holds, and `close`. */
export async function startRegistry() {
	/** Each package's document, by name, as npm reads it. */
	const packages = new Map();
	/** Each archive's bytes, by the path of its address. */
	const archives = new Map();
	let url = '';

	function publish(name, sent) {
		const known = packages.get(name) ?? { name, versions: {}, 'dist-tags': {} };
		for (const [version, manifest] of Object.entries(sent.versions)) {
			if (known.versions[version]) {
				return false;
			}
			const [attached] = Object.values(sent._attachments);
			const bytes = Buffer.from(attached.data, 'base64');
			const path = `/${name}/-/${version}.tgz`;
			archives.set(path, bytes);
			known.versions[version] = {
				...manifest,
				dist: {
					tarball: `${url}${path}`,
					shasum: createHash('sha1').update(bytes).digest('hex'),
					integrity: `sha512-${createHash('sha512').update(bytes).digest('base64')}`,
				},
			};
		}
		Object.assign(known['dist-tags'], sent['dist-tags']);
		packages.set(name, known);
		return true;
	}

	const server = createServer(async (request, response) => {
		const answer = (status, body) => {
			response.writeHead(status, { 'content-type': 'application/json' });
			response.end(JSON.stringify(body));
		};
		const path = decodeURIComponent(new URL(request.url, url).pathname);
		if (request.method === 'PUT') {
			const chunks = [];
			for await (const chunk of request) {
				chunks.push(chunk);
			}
			const sent = JSON.parse(Buffer.concat(chunks).toString());
			return publish(path.slice(1), sent)
				? answer(201, { ok: true })
				: answer(409, { error: 'That version is published already.' });
		}
		if (archives.has(path)) {
			response.writeHead(200, { 'content-type': 'application/octet-stream' });
			return response.end(archives.get(path));
		}
		const found = packages.get(path.slice(1));
		return found ? answer(200, found) : answer(404, { error: 'Not found' });
	});
	await new Promise((done) => server.listen(0, '127.0.0.1', done));
	url = `http://127.0.0.1:${server.address().port}`;
	return { url, packages, close: () => server.close() && server.closeAllConnections() };
}
