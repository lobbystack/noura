<script lang="ts">
	import { resolve } from '$app/paths';
	import LegalPage from '$lib/components/LegalPage.svelte';
	import { siteConfig } from '$lib/site-config';

	const legal = siteConfig.legal;
</script>

<LegalPage
	title="Cookie policy"
	seoTitle="Cookie Policy & No-Cookie Notice · Noura"
	description="How noura.app avoids cookies and browser storage, counts page views and download button clicks without cookies, and how to manage cookies in your browser."
	path="cookies/"
>
	<p class="note">
		noura.app uses no cookies. It counts page views and desktop download button
		clicks in cookieless mode and keeps no analytics identifier in your browser.
	</p>

	<h2>What cookies are</h2>
	<p>
		Cookies are small files a website saves in your browser. Similar tools, such
		as local storage, keep information on your device in the same way. This
		policy covers both.
	</p>

	<h2>On noura.app</h2>
	<p>
		The site sets no cookies and uses no local storage. SvelteKit, the framework
		behind the site, keeps scroll position and page state in session storage for
		the current tab, and the browser clears it when the tab closes. We count
		page views and desktop download button clicks with {legal.analyticsProvider}
		in cookieless mode, which sets no cookies, builds no person profiles, and
		keeps no identifier in your browser. The
		<a href={resolve('/privacy/')}>privacy policy</a>
		describes what {legal.analyticsProvider} receives.
	</p>

	<h2>On sync.noura.app</h2>
	<p>
		The sync account pages at sync.noura.app use essential cookies to run the
		service: <code>noura_session</code> keeps you signed in,
		<code>noura_lang</code> remembers the language you pick, and
		<code>noura_upgrade</code> carries a plan choice to checkout for up to 30
		minutes. They are SameSite, the session and checkout cookies are HttpOnly,
		and the session cookie is Secure on HTTPS. We set no analytics or
		advertising cookies there. The share viewer at <code>/s/…</code> remembers the
		highest version of a shared note your browser showed in local storage, under a
		key derived from the link's token hash, so it can warn you if a later visit shows
		an older version.
	</p>

	<h2>Other sites</h2>
	<p>
		Links to GitHub and other sites take you to services with their own cookie
		policies. GitHub may set cookies when you download Noura or visit our
		repository.
	</p>

	<h2>Your choices</h2>
	<p>
		You can block or delete cookies in your browser settings. The site and its
		visit count do not depend on cookies, so it keeps working if you block them.
		To turn off visit counting for a browser session, add <code>?noph</code> to
		any noura.app URL, or block <code>us.i.posthog.com</code> in your browser. The
		sync account pages need their cookies to sign in and check out; blocking them
		stops those pages from working.
	</p>

	<h2>Questions</h2>
	<p>
		Email <a href={`mailto:${legal.contactEmail}`}>{legal.contactEmail}</a>. The
		<a href={resolve('/privacy/')}>privacy policy</a> explains how we handle personal
		information.
	</p>
</LegalPage>

<style>
	code {
		font-size: 14px;
	}
</style>
