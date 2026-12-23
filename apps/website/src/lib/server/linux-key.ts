import { createHash } from 'node:crypto';
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { dev } from '$app/environment';

/**
 * The fingerprint of the key that signs Noura's Linux repositories. Docs name
 * it as `{{linux-key-fingerprint}}`, and it comes from the public key the
 * packages hold, so the site can't show another one. A build without that key
 * fails, since the install commands wouldn't work.
 */
const PLACEHOLDER = '{{linux-key-fingerprint}}';
// Every script in package.json runs from apps/website.
const KEY_FILE = resolve('../desktop/packaging/linux/repository.asc');

const ARMORED_KEY =
	/-----BEGIN PGP PUBLIC KEY BLOCK-----\r?\n(?:[^\r\n]+\r?\n)*\r?\n([A-Za-z0-9+/=\s]+?)\r?\n=[A-Za-z0-9+/]{4}\r?\n-----END PGP PUBLIC KEY BLOCK-----/g;

/**
 * Fingerprints of the version 4 primary keys in an armored file (RFC 4880,
 * 12.2). gpg gives each packet of such a key an old-format header: the tag in
 * bits 2 to 5, and in bits 0 and 1 the size of the length that follows.
 */
function keyFingerprints(armored: string): string[] {
	const fingerprints: string[] = [];
	for (const [, encoded] of armored.matchAll(ARMORED_KEY)) {
		const data = Buffer.from(encoded, 'base64');
		let position = 0;
		while (position < data.length) {
			const header = data.readUInt8(position);
			const size = 1 << (header & 3);
			if (header >> 6 !== 2 || size > 4)
				throw new Error(`${KEY_FILE} isn't a key gpg exported.`);
			const start = position + 1 + size;
			const end = start + data.readUIntBE(position + 1, size);
			if (((header >> 2) & 15) === 6 && data.readUInt8(start) === 4) {
				const length = Buffer.alloc(2);
				length.writeUInt16BE(end - start);
				const hash = createHash('sha1').update(Buffer.of(0x99)).update(length);
				hash.update(data.subarray(start, end));
				fingerprints.push(hash.digest('hex').toUpperCase());
			}
			position = end;
		}
	}
	return fingerprints;
}

export function fillLinuxKey(markdown: string): string {
	if (!markdown.includes(PLACEHOLDER)) return markdown;
	const fingerprints = existsSync(KEY_FILE)
		? keyFingerprints(readFileSync(KEY_FILE, 'utf8'))
		: [];
	if (fingerprints.length === 0) {
		if (dev) return markdown;
		throw new Error(
			`The Linux install commands need the repository key's fingerprint, and ${KEY_FILE} has none. docs/releasing.md explains how to create the key.`,
		);
	}
	return markdown.replaceAll(PLACEHOLDER, fingerprints.join(' '));
}
