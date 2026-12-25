import posthog from 'posthog-js/dist/module.slim.no-external';

/** Public project token for the Noura PostHog project. Safe in client code. */
const POSTHOG_TOKEN = 'phc_rSf9QTeSM5mXLgxjy8VuRda74Yxr3Utvzp9xsLDSz4qr';
const POSTHOG_HOST = 'https://us.i.posthog.com';
const PRODUCTION_HOSTNAME = 'noura.app';

export type DownloadPlatform = 'macos' | 'windows' | 'linux';
export type DownloadFormat = 'dmg' | 'msi' | 'appimage' | 'deb' | 'rpm';

export interface DownloadEvent {
	platform: DownloadPlatform;
	format: DownloadFormat;
	placement: string;
}

let started = false;
let excluded = false;

function start() {
	posthog.init(POSTHOG_TOKEN, {
		api_host: POSTHOG_HOST,
		cookieless_mode: 'always',
		capture_pageview: false,
		capture_pageleave: false,
		autocapture: false,
		capture_performance: false,
		capture_exceptions: false,
		disable_session_recording: true,
		disable_surveys: true,
		disable_surveys_automatic_display: true,
		disable_product_tours: true,
		disable_web_experiments: true,
		advanced_disable_flags: true,
		disable_external_dependency_loading: true,
		disable_persistence: true,
		person_profiles: 'never',
		internal_or_test_user_hostname: null,
	});
}

function ensureStarted(): boolean {
	if (typeof window === 'undefined') return false;
	if (window.location.hostname !== PRODUCTION_HOSTNAME) return false;
	if (new URLSearchParams(window.location.search).has('noph')) {
		excluded = true;
	}
	if (excluded) return false;
	if (!started) {
		started = true;
		start();
	}
	return true;
}

/**
 * Sends one `$pageview` for the current route on production `noura.app`.
 * Opening any URL with `?noph` turns tracking off for the rest of the
 * browser session.
 */
export function trackPageview(url: URL) {
	if (url.searchParams.has('noph')) {
		excluded = true;
		return;
	}
	if (!ensureStarted()) return;
	posthog.capture('$pageview');
}

/**
 * Sends one `download_clicked` event when a visitor clicks a desktop installer
 * link on production `noura.app`.
 */
export function trackDownload({ platform, format, placement }: DownloadEvent) {
	if (!ensureStarted()) return;
	posthog.capture('download_clicked', { platform, format, placement });
}
