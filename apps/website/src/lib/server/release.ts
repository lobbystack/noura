/**
 * The newest published release, read from GitHub once per build. Pages show
 * its version and date so readers and search engines can see how current the
 * app is. A failed request leaves those lines out instead of failing the build.
 */
import { siteConfig } from '$lib/site-config';

export interface Release {
	version: string;
	/** Publication date as YYYY-MM-DD, in UTC. */
	date: string;
	/** The release's notes on GitHub. */
	url: string;
}

const api = siteConfig.githubUrl.replace(
	'https://github.com/',
	'https://api.github.com/repos/',
);

let cached: Promise<Release | null> | undefined;

export function latestRelease(): Promise<Release | null> {
	cached ??= fetchLatest();
	return cached;
}

async function fetchLatest(): Promise<Release | null> {
	const headers: Record<string, string> = {
		accept: 'application/vnd.github+json',
		'user-agent': 'noura-website-build',
	};
	const token = process.env.GITHUB_TOKEN;
	if (token) headers.authorization = `Bearer ${token}`;
	try {
		const response = await fetch(`${api}/releases/latest`, {
			headers,
			signal: AbortSignal.timeout(10_000),
		});
		if (!response.ok) throw new Error(`GitHub answered ${response.status}`);
		const body: unknown = await response.json();
		return parseRelease(body);
	} catch (error) {
		console.warn(`Building without the latest release: ${String(error)}`);
		return null;
	}
}

function parseRelease(body: unknown): Release {
	const { tag_name, published_at, html_url } = (body ?? {}) as Record<
		string,
		unknown
	>;
	if (
		typeof tag_name !== 'string' ||
		typeof published_at !== 'string' ||
		typeof html_url !== 'string'
	)
		throw new Error('GitHub sent a release without a tag, date or URL');
	const date = new Date(published_at);
	if (Number.isNaN(date.getTime()))
		throw new Error(`GitHub sent an unreadable date: ${published_at}`);
	return {
		version: tag_name.replace(/^v/, ''),
		date: date.toISOString().slice(0, 10),
		url: html_url,
	};
}

/** Formats a YYYY-MM-DD date the way the site writes dates, such as "December 3, 2026". */
export const longDate = (isoDate: string) =>
	new Intl.DateTimeFormat('en-US', {
		dateStyle: 'long',
		timeZone: 'UTC',
	}).format(new Date(`${isoDate}T00:00:00Z`));
