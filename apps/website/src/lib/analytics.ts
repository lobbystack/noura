import posthog from 'posthog-js/dist/module.slim.no-external';

/** Public project token for the Noura PostHog project. Safe in client code. */
const POSTHOG_TOKEN = 'phc_rSf9QTeSM5mXLgxjy8VuRda74Yxr3Utvzp9xsLDSz4qr';
const POSTHOG_HOST = 'https://us.i.posthog.com';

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

/**
 * Sends one `$pageview` for the current route. Opening any URL with `?noph`
 * turns tracking off for the rest of the browser session.
 */
export function trackPageview(url: URL) {
	if (url.searchParams.has('noph')) {
		excluded = true;
		return;
	}
	if (excluded) return;
	if (!started) {
		started = true;
		start();
	}
	posthog.capture('$pageview');
}
